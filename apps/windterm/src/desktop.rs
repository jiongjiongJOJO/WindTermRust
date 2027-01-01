//! Terminal adapter for the multi-session workbench.
mod dialog;
mod explorer;
mod render;

use std::{
    collections::BTreeMap,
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
        if desk.pending.is_some() {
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
    pending: Option<(SessionId, Vec<u8>)>,
}

impl<'a> Desktop<'a> {
    fn new(config: &'a Config, size: (u16, u16)) -> Result<Self, Box<dyn Error>> {
        let sessions = config.create_profiles()?;
        let mut layout = WorkbenchLayout::default();
        for profile in config.sessions().iter().filter(|p| p.startup) {
            let id = sessions.find(&profile.name).ok_or("unknown session")?;
            layout.open_tab(id, profile.name.clone())?;
        }
        if layout.active_tab().is_none() {
            return Err("no startup session, specify a profile with startup = true".into());
        }
        let startup = layout.clone();
        let mut layout_path = config.layout_file();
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
            pending: None,
        };
        desk.resize()?;
        for tab in desk.layout.tabs() {
            let id = tab.session();
            let name = desk.sessions.get(id)?.name();
            let profile = config.sessions().iter().find(|p| p.name == name).unwrap();
            if !profile
                .endpoint()
                .is_ok_and(|endpoint| desk.sessions.connect(id, &endpoint).is_ok())
            {
                desk.sessions.start(id)?;
            }
            if config.auto_log() && desk.sessions.get(id)?.is_connected() {
                let _ =
                    desk.sessions
                        .start_logging(id, &config.log_directory(), config.log_limits());
            }
            let mut view = View::default();
            view.content.timestamps = config.workbench().timestamps;
            desk.views.insert(id, view);
        }
        desk.save();
        Ok(desk)
    }

    fn save(&mut self) {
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
        if self.size.0 >= 72 { 18 } else { 0 }
    }

    fn areas(&self) -> Vec<PaneArea> {
        let (cols, rows) = self.size;
        self.layout
            .areas(cols - self.sidebar(), rows.saturating_sub(3))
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
        let mut redraw = self.pending.is_some();
        for (&id, view) in &mut self.views {
            view.files.poll();
            redraw |= id == active && view.files.visible;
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
        if let Some((id, bytes)) = self.pending.take() {
            self.send(id, bytes);
        }
        Ok(redraw)
    }

    fn send(&mut self, id: SessionId, bytes: Vec<u8>) {
        match self.sessions.send(id, &bytes) {
            Ok(()) => self.views.get_mut(&id).unwrap().content.follow(),
            Err(SessionError::Channel(ChannelError::Busy)) => self.pending = Some((id, bytes)),
            Err(_) => self.notice = Some("Session disconnected"),
        }
    }

    fn event(&mut self, event: Event) -> Result<bool, Box<dyn Error>> {
        let id = self.active();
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
                        self.send(id, input::paste(&text, term.modes()));
                    }
                }
            }
            Event::Key(key) => {
                self.notice = None;
                if let Some(action) = shortcut(key, &self.config.workbench().quick_bar) {
                    self.action(action)?;
                } else if view.files.visible {
                    view.files.key(key);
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
                    let session = self.sessions.get(id)?;
                    let modes = session.terminal().unwrap().modes();
                    if let Input::Send(bytes) =
                        input::key(key, modes, session.protocol() == Protocol::Telnet)
                    {
                        self.send(id, bytes);
                    }
                }
            }
            Event::Paste(text) if !view.files.visible => {
                if let Some(dialog) = &mut self.dialog {
                    dialog.paste_query(self.sessions.get(id)?.terminal().unwrap().screen(), &text);
                } else {
                    self.dialog = Dialog::paste(text);
                    if self.dialog.is_none() {
                        self.notice = Some("Empty or oversized paste");
                    }
                }
            }
            Event::Mouse(mouse) if self.dialog.is_none() => match mouse.kind {
                MouseEventKind::Down(MouseButton::Left) => {
                    if let Some(hit) = self
                        .hotspots
                        .iter()
                        .find(|h| h.contains(mouse.column, mouse.row))
                    {
                        match hit.target {
                            render::Target::Action(action) => self.action(action)?,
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
            CloseTab if self.layout.tabs().len() > 1 => {
                self.layout.close_tab(active)?;
                if session.state() == SessionState::Running {
                    self.sessions.stop(id)?;
                }
                self.views.remove(&id);
            }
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
            _ if view.files.visible => self.notice = Some("Esc closes files"),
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
