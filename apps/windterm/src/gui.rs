//! The desktop owns native controls and per-instance presentation state.
//! SessionManager owns the only VT parser for each live terminal.
mod controls;
mod dialogs;
mod files;
mod input;
mod panels;
mod state;
mod terminal;
mod worker;

use dialogs::Dialog;
use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Ui, Vec2, pos2, vec2};
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    error::Error,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use windterm_config::{
    Config, ConfigFile, QuickAction as Action, SessionProfile, WorkbenchSettings,
};
use windterm_protocol::Protocol;
use windterm_session::{SessionId, SessionManager};
use windterm_terminal::{Rgb, Terminal};
use windterm_workbench::{
    GroupNode, Groups, Instance as Id, Placement, TerminalView, WorkbenchLayout,
};
use worker::{Link, Request, Update};

const SHELL: Id = 0;
const LOCAL: &str = "builtin/local";
const MAX_SEND: usize = 1024 * 1024;
const ACCENT: Color32 = Color32::from_rgb(45, 178, 201);
const LIVE: Color32 = Color32::from_rgb(63, 186, 136);
const WARN: Color32 = Color32::from_rgb(225, 136, 70);

fn default_path() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        env::var_os("HOME").map(|p| PathBuf::from(p).join("Library/Application Support"))
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
    }?;
    Some(base.join("WindTermRust/settings.toml"))
}

pub fn run(path: Option<PathBuf>, profile: Option<String>) -> Result<(), Box<dyn Error>> {
    let implicit = path.is_none();
    let path = path.or_else(default_path);
    let mut warning = false;
    let (store, cfg) = match path.as_ref().map(|p| ConfigFile::open(p.clone(), implicit)) {
        Some(Ok((file, cfg))) => (Some(file), cfg),
        Some(Err(e)) if !implicit => return Err(e.into()),
        _ => {
            warning = true;
            (None, Config::default())
        }
    };
    if profile
        .as_ref()
        .is_some_and(|name| !cfg.sessions().iter().any(|s| &s.name == name))
    {
        return Err("unknown session".into());
    }
    let layout = if profile.is_some() || warning || cfg.workbench().choose_sessions {
        None
    } else {
        cfg.layout_file()
            .map(|p| {
                let mut v2 = p.as_os_str().to_owned();
                v2.push(".v2.toml");
                PathBuf::from(v2)
            })
            .or_else(|| path.map(|p| p.with_extension("layout.v2.toml")))
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1366., 768.])
            .with_min_inner_size([460., 310.])
            .with_transparent(true),
        ..Default::default()
    };
    eframe::run_native(
        "WindTermRust",
        options,
        Box::new(move |cc| {
            fonts(&cc.egui_ctx);
            let mut desk = Desk::new(cc.egui_ctx.clone(), cfg, store, layout, profile);
            if warning {
                desk.note = "Settings unavailable · Using defaults".into();
            }
            Ok(Box::new(desk))
        }),
    )
    .map_err(|_| "cannot open desktop window".into())
}

fn fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for (i, paths) in [
        &[
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
            "/System/Library/Fonts/PingFang.ttc",
            "C:/Windows/Fonts/msyh.ttc",
            "C:/Windows/Fonts/simsun.ttc",
        ][..],
        &[
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
            "C:/Windows/Fonts/seguisym.ttf",
            "/System/Library/Fonts/Apple Symbols.ttf",
        ],
    ]
    .iter()
    .enumerate()
    {
        if let Some(data) = paths.iter().find_map(|path| std::fs::read(path).ok()) {
            let key = format!("fallback-{i}");
            fonts
                .font_data
                .insert(key.clone(), egui::FontData::from_owned(data).into());
            for family in [egui::FontFamily::Monospace, egui::FontFamily::Proportional] {
                fonts.families.entry(family).or_default().push(key.clone());
            }
        }
    }
    ctx.set_fonts(fonts);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    Idle,
    Connecting,
    Running,
    Exited(Option<u32>),
    Failed(windterm_protocol::Error),
}
impl Status {
    fn label(self) -> String {
        match self {
            Self::Idle => "Disconnected".into(),
            Self::Connecting => "Connecting…".into(),
            Self::Running => "Connected".into(),
            Self::Exited(Some(n)) => format!("Exited ({n})"),
            Self::Exited(None) => "Disconnected".into(),
            Self::Failed(e) => format!("Failed · {e}"),
        }
    }
    fn color(self) -> Color32 {
        match self {
            Self::Running => LIVE,
            Self::Failed(_) => WARN,
            Self::Connecting => ACCENT,
            _ => Color32::GRAY,
        }
    }
}

struct Tab {
    sid: SessionId,
    profile: SessionProfile,
    link: Option<Link>,
    status: Status,
    view: TerminalView,
    screen: terminal::ScreenState,
    files: files::Filer,
    local: bool,
    line: String,
    focus_line: bool,
    completion: Option<usize>,
    address: String,
    generation: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Bottom {
    #[default]
    Sender,
    Transfers,
    Shell,
    Open,
}

struct Desk {
    ctx: egui::Context,
    config: Config,
    store: Option<ConfigFile>,
    layout: Option<PathBuf>,
    groups: Groups,
    tabs: BTreeMap<Id, Tab>,
    sessions: SessionManager,
    next_id: Id,
    rotate: usize,
    tab_events: Vec<(usize, egui::Event)>,
    retiring: Vec<std::thread::JoinHandle<()>>,
    dialog: Option<Dialog>,
    filter: String,
    open_filter: String,
    bottom: Bottom,
    shell_focus: bool,
    focus: bool,
    locked: bool,
    hidden_pointer: bool,
    sync: BTreeSet<Id>,
    broadcast: bool,
    sender: String,
    ending: usize,
    sender_all: bool,
    note: String,
    dragging: Option<Id>,
    search: dialogs::Search,
    style: Option<(bool, u8)>,
    command_group: String,
}

impl eframe::App for Desk {
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        self.reserve_tabs(ctx, input);
    }
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.frame(ctx);
    }
}

#[cfg(test)]
mod tests;
