//! Terminal adapter for the multi-session workbench.
mod dialog;
mod editor;
mod interaction;
mod menu;
#[cfg(feature = "native")]
pub(crate) mod native;
mod picker;
use editor::{Edit, Editor};
use interaction::Selection;
use menu::Menu;
mod explorer;
mod render;

use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    error::Error,
    io::{self, BufWriter, IsTerminal},
    path::PathBuf,
    time::Duration,
};

use crossterm::{
    cursor::{Hide, Show},
    event::{
        self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
        Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
    },
    execute,
    style::{Attribute, SetAttribute},
    terminal::{self, DisableLineWrap, EnableLineWrap, EnterAlternateScreen, LeaveAlternateScreen},
};
use dialog::Dialog;
use explorer::Files;
use render::{Hotspot, truncate};
use windterm_config::{Config, QuickAction};
use windterm_protocol::{Error as ChannelError, Protocol};
use windterm_session::{SessionError, SessionEvent, SessionId, SessionManager, SessionState};
use windterm_workbench::{
    Direction, PaneArea, SessionTree, SftpClient, TabId, TerminalView, WorkbenchLayout,
};

use crate::input::{self, Input};

struct Console;

impl Console {
    fn enter() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        let console = Self;
        execute!(
            io::stdout(),
            EnterAlternateScreen,
            Hide,
            DisableLineWrap,
            EnableBracketedPaste,
            EnableMouseCapture
        )?;
        Ok(console)
    }
}

impl Drop for Console {
    fn drop(&mut self) {
        let _ = execute!(
            io::stdout(),
            SetAttribute(Attribute::Reset),
            DisableMouseCapture,
            DisableBracketedPaste,
            EnableLineWrap,
            Show,
            LeaveAlternateScreen
        );
        let _ = terminal::disable_raw_mode();
    }
}

pub fn run(config: &Config) -> Result<(), Box<dyn Error>> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("--gui requires an interactive terminal".into());
    }
    let mut desk = Desktop::new(config, terminal::size()?)?;
    let _console = Console::enter()?;
    let mut output = BufWriter::new(io::stdout());
    let mut redraw = true;
    loop {
        redraw |= desk.drain()?;
        if redraw {
            desk.draw(&mut output)?;
            redraw = false;
        }
        if !desk.pending.is_empty() {
            // Keep draining output until the entire event can be queued.
            std::thread::sleep(Duration::from_millis(2));
        } else if event::poll(Duration::from_millis(30))? {
            if desk.event(event::read()?)? {
                return Ok(());
            }
            redraw = true;
        }
    }
}

#[derive(Default)]
struct View {
    content: TerminalView,
    files: Files,
    primary: Option<TerminalView>,
    editor: Option<Editor>,
    sender: bool,
    pair: bool,
}

struct Desktop<'a> {
    config: &'a Config,
    sessions: SessionManager,
    startup: WorkbenchLayout,
    layout: WorkbenchLayout,
    layout_path: Option<PathBuf>,
    tree: SessionTree,
    views: BTreeMap<SessionId, View>,
    dialog: Option<Dialog>,
    size: (u16, u16),
    hotspots: Vec<Hotspot>,
    notice: Option<&'static str>,
    pending: VecDeque<(SessionId, Vec<u8>)>,
    sync: BTreeSet<SessionId>,
    menu: Option<Menu>,
    picker: Option<picker::Picker>,
    shell: Option<SessionId>,
    zh: bool,
    theme: String,
    selection: Option<Selection>,
    focus: bool,
    locked: bool,
    shell_open: bool,
    copy_pending: bool,
    selected: String,
    clipboard: String,
}

impl<'a> Desktop<'a> {
    fn new(config: &'a Config, size: (u16, u16)) -> Result<Self, Box<dyn Error>> {
        let sessions = config.create_profiles()?;
        let picker = config
            .workbench()
            .choose_sessions
            .then(|| picker::Picker::new(config, &sessions));
        let mut layout = WorkbenchLayout::default();
        for profile in config
            .sessions()
            .iter()
            .filter(|p| p.startup || picker.is_some())
        {
            let id = sessions.find(&profile.name).ok_or("unknown session")?;
            layout.open_tab(id, profile.name.clone())?;
        }
        if layout.active_tab().is_none() {
            return Err("no startup session, specify a profile with startup = true".into());
        }
        let startup = layout.clone();
        let mut layout_path = config.layout_file().filter(|_| picker.is_none());
        let mut notice = None;
        if let Some(path) = &layout_path {
            match WorkbenchLayout::load(path, &layout, &sessions) {
                Ok(Some(restored)) => layout = restored,
                Ok(None) => (),
                Err(_) => {
                    // Never overwrite an unreadable or unrelated file.
                    layout_path = None;
                    notice = Some("Invalid layout, using startup tabs");
                }
            }
        }
        let mut desk = Self {
            config,
            tree: SessionTree::from_manager(&sessions),
            sessions,
            startup,
            layout,
            layout_path,
            views: BTreeMap::new(),
            dialog: None,
            size,
            hotspots: Vec::new(),
            notice,
            pending: VecDeque::new(),
            sync: BTreeSet::new(),
            menu: None,
            picker,
            shell: None,
            zh: matches!(config.workbench().language.as_str(), "zh" | "zh-CN"),
            theme: config.theme_name().to_owned(),
            selection: None,
            focus: false,
            locked: false,
            shell_open: false,
            copy_pending: false,
            selected: String::new(),
            clipboard: String::new(),
        };
        if desk.picker.is_some() {
            return Ok(desk);
        }
        desk.resize()?;
        let ids: Vec<_> = desk.layout.tabs().map(|t| t.session()).collect();
        for id in ids {
            desk.start_tab(id)?;
        }
        desk.save();
        Ok(desk)
    }

    fn save(&mut self) {
        // Never restore a non-startup profile without an explicit selection.
        if self.layout.tabs().any(|tab| {
            !self
                .startup
                .tabs()
                .any(|saved| saved.session() == tab.session())
        }) {
            return;
        }
        if self.layout_path.as_ref().is_some_and(|path| {
            self.layout
                .save(path, &self.startup, &self.sessions)
                .is_err()
        }) {
            self.notice = Some("Cannot save layout");
        }
    }

    fn session(&self, tab: TabId) -> SessionId {
        self.layout.tab(tab).unwrap().session()
    }

    fn active(&self) -> SessionId {
        self.session(self.layout.active_tab().unwrap())
    }

    fn sidebar(&self) -> u16 {
        if !self.focus && self.size.0 >= 72 {
            18
        } else {
            0
        }
    }

    fn header_height(&self) -> u16 {
        if self.focus { 0 } else { 2 }
    }

    fn areas(&self) -> Vec<PaneArea> {
        let (cols, rows) = self.size;
        self.layout.areas(
            cols - self.sidebar(),
            rows.saturating_sub(self.header_height() + 1 + self.shell_height()),
        )
    }

    // Use the edge of the session tree for the clock where possible. In
    // other panes the PTY needs to know how many columns remain for text.
    fn clock_width(&self, area: PaneArea) -> u16 {
        let timestamps = self
            .views
            .get(&self.session(area.tab))
            .map_or(self.config.workbench().timestamps, |v| v.content.timestamps);
        if timestamps && (area.width >= 18 || self.clock_in_sidebar(area)) {
            9
        } else {
            0
        }
    }

    fn clock_in_sidebar(&self, area: PaneArea) -> bool {
        area.x == 0 && self.sidebar() >= 9
    }

    fn text_columns(&self, area: PaneArea) -> usize {
        let gutter = if self.clock_in_sidebar(area) {
            0
        } else {
            self.clock_width(area)
        };
        usize::from(area.width.saturating_sub(1 + gutter).max(1))
    }

    fn resize(&mut self) -> Result<(), SessionError> {
        self.sessions.select(self.active())?;
        if self.size.0 < 8 || self.size.1 < 5 {
            return Ok(());
        }
        if let Some(id) = self.shell.filter(|_| self.shell_height() > 1) {
            let size = self.sessions.get(id)?.options();
            let columns = usize::from(self.size.0.min(1024));
            let rows = usize::from(self.shell_height() - 1);
            if (size.columns(), size.rows()) != (columns, rows) {
                let _ = self.sessions.resize(id, columns, rows);
            }
        }
        for area in self.areas() {
            let id = self.session(area.tab);
            let cols = self.text_columns(area);
            let rows = usize::from(area.height.saturating_sub(1).max(1));
            let current = self.sessions.get(id)?.options();
            if (cols, rows) != (current.columns(), current.rows()) {
                match self.sessions.resize(id, cols, rows) {
                    Err(SessionError::InvalidSize | SessionError::Channel(_)) => {
                        self.notice = Some("Pane resize failed")
                    }
                    result => result?,
                }
            }
        }
        Ok(())
    }

    fn drain(&mut self) -> Result<bool, SessionError> {
        let active = self.active();
        let mut redraw = !self.pending.is_empty();
        for (&id, view) in &mut self.views {
            redraw |= view.files.poll() && id == active && view.files.visible;
            if !self.sessions.get(id)?.is_connected() {
                continue;
            }
            for _ in 0..8 {
                match self.sessions.poll(id, Duration::ZERO) {
                    Ok(SessionEvent::Output(_)) => redraw = true,
                    Ok(SessionEvent::Pending) => break,
                    Ok(SessionEvent::Closed(_)) | Err(SessionError::Channel(_)) => {
                        redraw = true;
                        break;
                    }
                    Err(error) => return Err(error),
                }
            }
            let alternate = self.sessions.get(id)?.terminal().unwrap().is_alternate();
            if view.primary.is_some() != alternate {
                let timestamps = view.content.timestamps;
                if alternate {
                    view.primary = Some(std::mem::take(&mut view.content));
                } else {
                    view.content = view.primary.take().unwrap_or_default();
                }
                view.content.timestamps = timestamps;
                if id == active && !matches!(self.dialog, Some(Dialog::Paste { .. })) {
                    self.dialog = None;
                }
            }
        }
        if !self.locked {
            for (id, bytes) in std::mem::take(&mut self.pending) {
                self.send(id, bytes);
            }
        }
        Ok(redraw)
    }

    fn send(&mut self, id: SessionId, bytes: Vec<u8>) {
        match self.sessions.send(id, &bytes) {
            Ok(()) => self.views.get_mut(&id).unwrap().content.follow(),
            Err(SessionError::Channel(ChannelError::Busy)) => self.pending.push_back((id, bytes)),
            Err(_) => self.notice = Some("Session disconnected"),
        }
    }

    fn event(&mut self, event: Event) -> Result<bool, Box<dyn Error>> {
        let id = self.active();
        if self.picker.is_some() {
            return self.choose(event);
        }
        if self.locked && !matches!(event, Event::Resize(..)) {
            if matches!(event,Event::Key(key) if key.kind != KeyEventKind::Release && key.modifiers==KeyModifiers::CONTROL && key.code==KeyCode::Char('l'))
            {
                self.locked = false;
            }
            return Ok(false);
        }
        let view = self.views.get_mut(&id).unwrap();
        match event {
            Event::Resize(cols, rows) => {
                self.size = (cols, rows);
                self.resize()?;
            }
            Event::Key(key) if key.kind == KeyEventKind::Release => (),
            Event::Key(key)
                if key.modifiers.contains(KeyModifiers::CONTROL)
                    && matches!(key.code, KeyCode::Char(']' | '5')) =>
            {
                return Ok(true);
            }
            Event::Key(key) if self.menu.is_some() => self.menu_key(key)?,
            Event::Key(key) if self.dialog.is_some() => {
                let term = self.sessions.get(id)?.terminal().unwrap();
                match self
                    .dialog
                    .as_mut()
                    .unwrap()
                    .key(key, term.screen(), &mut view.content)
                {
                    dialog::Result::Keep => (),
                    dialog::Result::Close => self.dialog = None,
                    dialog::Result::Send(text) => {
                        self.dialog = None;
                        self.paste(&text)?;
                    }
                }
            }
            Event::Key(key) => {
                self.notice = None;
                if let Some(action) = shortcut(key, &self.config.workbench().quick_bar) {
                    self.action(action)?;
                } else if view.files.visible {
                    view.files.key(key);
                } else if self.shell_open {
                    if key.code == KeyCode::Esc {
                        self.toggle_shell()?;
                    } else {
                        self.dispatch(key)?;
                    }
                } else if let Some(editor) = &mut view.editor {
                    let screen = self.sessions.get(id)?.terminal().unwrap().screen();
                    match editor.key(key, screen, &self.config.workbench().snippets) {
                        Edit::Continue => {}
                        Edit::Close => {
                            view.editor = None;
                            view.sender = false;
                        }
                        Edit::Send(bytes) if view.sender => {
                            view.editor = None;
                            view.sender = false;
                            self.send(id, bytes);
                        }
                        Edit::Send(bytes) => {
                            for target in self.targets() {
                                self.send(target, bytes.clone());
                            }
                        }
                    }
                } else if key.modifiers == KeyModifiers::SHIFT
                    && matches!(key.code, KeyCode::PageUp | KeyCode::PageDown)
                {
                    let rows = self
                        .sessions
                        .get(id)?
                        .options()
                        .rows()
                        .saturating_sub(1)
                        .max(1) as isize;
                    self.scroll_session(
                        id,
                        if key.code == KeyCode::PageUp {
                            -rows
                        } else {
                            rows
                        },
                    )?;
                } else if key.modifiers == KeyModifiers::ALT
                    && matches!(key.code, KeyCode::Char('-' | '='))
                {
                    self.layout
                        .adjust_active_split(if key.code == KeyCode::Char('-') {
                            -5
                        } else {
                            5
                        });
                    self.resize()?;
                    self.save();
                } else if key.code == KeyCode::Esc && !view.content.following() {
                    view.content.follow();
                } else {
                    self.dispatch(key)?;
                }
            }
            Event::Paste(_) if self.menu.is_some() => {}
            Event::Paste(text) if !view.files.visible => {
                if let Some(dialog) = &mut self.dialog {
                    dialog.paste_query(self.sessions.get(id)?.terminal().unwrap().screen(), &text);
                } else if let Some(editor) = view.editor.as_mut().filter(|_| !self.shell_open) {
                    editor.paste(&text);
                } else {
                    self.dialog = Dialog::paste(text);
                    if self.dialog.is_none() {
                        self.notice = Some("Empty or oversized paste");
                    }
                }
            }
            Event::Mouse(mouse) if self.dialog.is_none() && self.menu.is_none() => match mouse.kind
            {
                MouseEventKind::Down(button @ (MouseButton::Right | MouseButton::Middle))
                    if !view.files.visible =>
                {
                    let settings = self.config.workbench();
                    if (button == MouseButton::Right && settings.right_paste)
                        || (button == MouseButton::Middle && settings.middle_paste)
                    {
                        self.dialog = Dialog::paste(self.clipboard.clone());
                    }
                }
                MouseEventKind::Drag(MouseButton::Left) | MouseEventKind::Up(MouseButton::Left)
                    if !view.files.visible =>
                {
                    self.select_at(mouse, false);
                }
                MouseEventKind::Down(MouseButton::Left) => {
                    if !view.files.visible {
                        self.select_at(mouse, true);
                    }
                    if let Some(hit) = self
                        .hotspots
                        .iter()
                        .find(|h| h.contains(mouse.column, mouse.row))
                    {
                        match hit.target {
                            render::Target::Action(action) => self.action(action)?,
                            render::Target::Session(id) => {
                                self.activate_session(id)?;
                                self.resize()?;
                                self.save();
                            }
                            render::Target::Tab(tab) => {
                                self.layout.activate_tab(tab)?;
                                self.resize()?;
                                self.save();
                            }
                        }
                    }
                }
                MouseEventKind::ScrollUp | MouseEventKind::ScrollDown if !view.files.visible => {
                    if let Some(hit) = self
                        .hotspots
                        .iter()
                        .find(|h| h.contains(mouse.column, mouse.row))
                    {
                        if let render::Target::Tab(tab) = hit.target {
                            let target = self.session(tab);
                            self.scroll_session(
                                target,
                                if mouse.kind == MouseEventKind::ScrollUp {
                                    -3
                                } else {
                                    3
                                },
                            )?;
                        }
                    }
                }
                _ => (),
            },
            _ => (),
        }
        Ok(false)
    }

    fn scroll_session(&mut self, id: SessionId, delta: isize) -> Result<(), SessionError> {
        let screen = self.sessions.get(id)?.terminal().unwrap().screen();
        self.views
            .get_mut(&id)
            .unwrap()
            .content
            .scroll(screen, delta, screen.rows().len());
        Ok(())
    }

    fn action(&mut self, action: QuickAction) -> Result<(), Box<dyn Error>> {
        use QuickAction::*;
        self.notice = None;
        let active = self.layout.active_tab().unwrap();
        let id = self.session(active);
        let session = self.sessions.get(id)?;
        let screen = session.terminal().unwrap().screen();
        let view = self.views.get_mut(&id).unwrap();
        let original = self.layout.clone();
        match action {
            Files => {
                let client = self
                    .config
                    .sessions()
                    .iter()
                    .find(|p| p.name == session.name())
                    .and_then(|p| p.endpoint().ok())
                    .and_then(|endpoint| SftpClient::new(&endpoint).ok());
                view.files.toggle(client);
            }
            Log => {
                if session.is_logging() {
                    self.sessions.stop_logging(id)?;
                    self.notice = Some("Logging stopped");
                } else if self
                    .sessions
                    .start_logging(id, &self.config.log_directory(), self.config.log_limits())
                    .is_err()
                {
                    self.notice = Some("Cannot start logging");
                }
            }
            NextTab => {
                let tabs: Vec<_> = self.layout.tabs().map(|t| t.id()).collect();
                let index = tabs.iter().position(|&t| t == active).unwrap();
                self.layout.activate_tab(tabs[(index + 1) % tabs.len()])?;
            }
            NextPane => {
                let panes = self.layout.panes();
                let index = panes.iter().position(|&(_, t)| t == active).unwrap();
                self.layout
                    .activate_pane(panes[(index + 1) % panes.len()].0)?;
            }
            CloseTab if self.layout.tabs().len() > 1 => self.close(active)?,
            CloseTab => self.notice = Some("Cannot close last tab"),
            Split | SplitHorizontal => {
                let panes = self.layout.panes();
                let next = self
                    .layout
                    .tabs()
                    .map(|t| t.id())
                    .find(|t| !panes.iter().any(|(_, open)| open == t));
                if let Some(tab) = next {
                    let direction = if action == Split {
                        Direction::Vertical
                    } else {
                        Direction::Horizontal
                    };
                    self.layout.split_active(direction, tab)?;
                } else {
                    self.notice = Some("No hidden tab to split");
                }
            }
            Lock => {
                self.pending.clear();
                self.locked = true;
            }
            _ if view.files.visible => self.notice = Some("Esc closes files"),
            Palette | Tabs | Sessions | Sync | Sender | SearchAll | Theme | WebSearch => {
                self.open_menu(action)
            }
            Language => self.zh = !self.zh,
            Focus => {
                self.focus = !self.focus;
                self.resize()?;
            }
            Pair => view.pair = !view.pair,
            LocalInput => {
                view.editor = if view.editor.is_none() {
                    Some(Editor::default())
                } else {
                    None
                };
                view.sender = false;
            }
            Reconnect => {
                if session.state() == SessionState::Running {
                    self.sessions.stop(id)?;
                }
                self.start_tab(id)?;
            }
            Shell => self.toggle_shell()?,
            TabColor => {
                let color = match self.layout.tab(active).unwrap().color() {
                    None => Some([87, 184, 222]),
                    Some([87, 184, 222]) => Some([232, 158, 92]),
                    _ => None,
                };
                self.layout.set_tab_color(active, color)?;
            }
            CloseRight => {
                let right: Vec<_> = self
                    .layout
                    .tabs()
                    .map(|t| t.id())
                    .skip_while(|&t| t != active)
                    .skip(1)
                    .collect();
                for tab in right {
                    self.close(tab)?;
                }
                self.layout.activate_tab(active)?;
            }
            Search => self.dialog = Some(Dialog::find()),
            Outline => self.dialog = Some(Dialog::outline(screen)),
            Timestamps => {
                view.content.timestamps = !view.content.timestamps;
                self.resize()?;
            }
            Follow => view.content.follow(),
            Fold => {
                if let Some(section) = view.content.focused_section(screen) {
                    view.content.toggle_fold(section);
                } else {
                    self.notice = Some("No foldable section");
                }
            }
        }
        if original != self.layout {
            self.resize()?;
            self.save();
        }
        Ok(())
    }
}

fn shortcut(key: KeyEvent, bar: &[QuickAction]) -> Option<QuickAction> {
    use KeyCode::*;
    use QuickAction::*;
    match (key.modifiers, key.code) {
        (KeyModifiers::NONE, F(n @ 1..=12)) => bar.get(usize::from(n - 1)).copied(),
        (KeyModifiers::CONTROL, Char('p')) => Some(Palette),
        (KeyModifiers::CONTROL, Char('l')) => Some(Lock),
        (KeyModifiers::SHIFT, Enter) | (KeyModifiers::ALT, Char('i')) => Some(LocalInput),
        (KeyModifiers::ALT, Char('g')) => Some(Shell),
        (KeyModifiers::CONTROL, Char('e')) => Some(Files),
        (KeyModifiers::CONTROL, Char('f')) => Some(Search),
        (KeyModifiers::CONTROL, Char('s')) => Some(Split),
        (KeyModifiers::CONTROL, Char('w')) => Some(CloseTab),
        (KeyModifiers::CONTROL, Tab) => Some(NextTab),
        (KeyModifiers::ALT, Char('s')) => Some(SplitHorizontal),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::MouseEvent;

    fn press(desk: &mut Desktop<'_>, code: KeyCode) {
        let key = KeyEvent::new(code, KeyModifiers::NONE);
        assert!(!desk.event(Event::Key(key)).unwrap());
    }

    #[test]
    fn picker_starts_only_checked_sessions_and_palette_finds_a_tab() {
        let config = Config::from_toml(
            "sessions = [{name='one',protocol='tcp'}, {name='two',protocol='tcp'}, \
             {name='three',protocol='tcp',startup=false}]\n[workbench]\nchoose_sessions=true",
        )
        .unwrap();
        let mut desk = Desktop::new(&config, (100, 18)).unwrap();
        assert!(desk.views.is_empty());
        for key in [
            KeyCode::Down,
            KeyCode::Char(' '),
            KeyCode::Down,
            KeyCode::Char(' '),
            KeyCode::Enter,
        ] {
            press(&mut desk, key);
        }
        let tabs: Vec<_> = desk.layout.tabs().map(|tab| tab.title()).collect();
        assert_eq!(tabs, ["one", "three"]);
        let skipped = desk.sessions.find("two").unwrap();
        assert_eq!(
            desk.sessions.get(skipped).unwrap().state(),
            SessionState::Idle
        );

        desk.action(QuickAction::Palette).unwrap();
        for query in ["find tab", "ONE"] {
            for ch in query.chars() {
                press(&mut desk, KeyCode::Char(ch));
            }
            press(&mut desk, KeyCode::Enter);
        }
        let first = desk.sessions.find("one").unwrap();
        assert_eq!(desk.active(), first);
        desk.action(QuickAction::Sync).unwrap();
        for key in [KeyCode::Enter, KeyCode::Down, KeyCode::Enter, KeyCode::Esc] {
            press(&mut desk, key);
        }
        assert_eq!(desk.targets().len(), 2);
        desk.action(QuickAction::CloseRight).unwrap();
        assert_eq!(desk.active(), first);
        assert_eq!(desk.layout.tabs().len(), 1);
        assert_eq!(desk.targets(), [first]);
    }

    #[test]
    fn focus_and_lock_keep_the_active_editor_and_restore_the_layout() {
        let config = Config::from_toml("sessions = [{name='one',protocol='tcp'}]").unwrap();
        let mut desk = Desktop::new(&config, (100, 18)).unwrap();
        let id = desk.active();
        let size = desk.sessions.get(id).unwrap().options();
        desk.action(QuickAction::Focus).unwrap();
        assert!(desk.sessions.get(id).unwrap().options().columns() > size.columns());
        desk.action(QuickAction::LocalInput).unwrap();
        press(&mut desk, KeyCode::Char('a'));
        let before = desk.views[&id].editor.as_ref().unwrap().status();
        let lock = Event::Key(KeyEvent::new(KeyCode::Char('l'), KeyModifiers::CONTROL));
        desk.event(lock.clone()).unwrap();
        assert!(desk.locked);
        press(&mut desk, KeyCode::Char('b'));
        desk.event(Event::Paste("ignored".into())).unwrap();
        desk.event(lock).unwrap();
        assert!(!desk.locked);
        assert_eq!(desk.views[&id].editor.as_ref().unwrap().status(), before);
        desk.action(QuickAction::Focus).unwrap();
        assert_eq!(desk.sessions.get(id).unwrap().options(), size);
    }

    #[test]
    fn wheel_targets_the_pointed_pane_without_changing_keyboard_focus() {
        let config = Config::from_toml(
            "sessions = [{name='one',protocol='tcp'}, {name='two',protocol='tcp'}]",
        )
        .unwrap();
        let mut desk = Desktop::new(&config, (100, 18)).unwrap();
        desk.action(QuickAction::Split).unwrap();
        let active = desk.active();
        let other = desk.session(desk.areas()[0].tab);
        assert_ne!(active, other);
        for id in [active, other] {
            desk.sessions.feed(id, &b"line\r\n".repeat(30)).unwrap();
        }
        desk.draw(&mut Vec::new()).unwrap();
        let wheel = MouseEvent {
            kind: MouseEventKind::ScrollUp,
            column: desk.sidebar() + 1,
            row: 5,
            modifiers: KeyModifiers::NONE,
        };
        desk.event(Event::Mouse(wheel)).unwrap();
        assert_eq!(desk.active(), active);
        assert!(desk.views[&active].content.following());
        assert!(!desk.views[&other].content.following());
        desk.event(Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            ..wheel
        }))
        .unwrap();
        assert_eq!(desk.active(), other);
        desk.action(QuickAction::Follow).unwrap();
        assert!(desk.views[&other].content.following());
    }

    #[test]
    fn a_minimized_window_preserves_terminal_contents() {
        let config = Config::from_toml("sessions = [{name='one',protocol='tcp'}]").unwrap();
        let mut desk = Desktop::new(&config, (80, 24)).unwrap();
        let id = desk.active();
        desk.sessions.feed(id, b"still here").unwrap();
        desk.event(Event::Resize(0, 0)).unwrap();
        desk.draw(&mut Vec::new()).unwrap();
        desk.event(Event::Resize(80, 24)).unwrap();
        assert!(
            desk.sessions
                .get(id)
                .unwrap()
                .terminal()
                .unwrap()
                .screen()
                .rows()[0]
                .text()
                == "still here"
        );
    }
}
