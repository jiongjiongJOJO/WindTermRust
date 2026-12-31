//! A small desktop-workbench adapter.  The state model lives in
//! `windterm-workbench`, while this adapter supplies a terminal renderer so the
//! feature is usable on systems where a native window backend is not present.

use std::{error::Error, io::{self, BufWriter, IsTerminal, Write}, time::Duration};

use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{self, Event, KeyCode, KeyEvent, KeyModifiers},
    execute, queue,
    style::{Attribute, Print, SetAttribute},
    terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
};
use windterm_config::Config;
use windterm_session::{SessionEvent, SessionId, SessionManager, SessionState};
use windterm_workbench::{Direction, SessionTree, WorkbenchLayout};

struct Console;

impl Console {
    fn enter() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        execute!(io::stdout(), EnterAlternateScreen, Hide)?;
        Ok(Self)
    }
}

impl Drop for Console {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), Show, LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}

pub fn run(config: &Config) -> Result<(), Box<dyn Error>> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("--gui requires an interactive terminal".into());
    }
    let mut sessions = config.create_profiles()?;
    let mut layout = WorkbenchLayout::default();
    for profile in config.sessions().iter().filter(|profile| profile.startup) {
        let id = sessions.find(&profile.name).ok_or("unknown session")?;
        match profile.endpoint() {
            Ok(endpoint) => {
                if sessions.connect(id, &endpoint).is_err() {
                    sessions.start(id)?;
                }
            }
            Err(_) => sessions.start(id)?,
        }
        layout.open_tab(id, profile.name.clone())?;
    }
    if layout.active_tab().is_none() {
        return Err("no startup session, specify a profile with startup = true".into());
    }
    let tree = SessionTree::from_manager(&sessions);
    let _console = Console::enter()?;
    let mut output = BufWriter::new(io::stdout());
    loop {
        drain(&mut sessions)?;
        draw(&mut output, &sessions, &layout, &tree)?;
        if !event::poll(Duration::from_millis(30))? {
            continue;
        }
        match event::read()? {
            Event::Key(key) if is_close(key) => return Ok(()),
            Event::Key(key) if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Tab => {
                activate_next(&mut layout);
            }
            Event::Key(key) if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('w') => {
                close_active(&mut sessions, &mut layout)?;
                if layout.active_tab().is_none() {
                    return Ok(());
                }
            }
            Event::Key(key) if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('s') => {
                split_with_next(&mut layout);
            }
            Event::Key(key) => send_key(&mut sessions, &layout, key)?,
            Event::Resize(columns, rows) if columns > 24 && rows > 2 => resize_active(&mut sessions, &layout, columns - 24, rows - 2)?,
            _ => {}
        }
    }
}

fn drain(sessions: &mut SessionManager) -> Result<(), Box<dyn Error>> {
    let ids: Vec<_> = sessions.iter().map(|session| session.id()).collect();
    for id in ids {
        if !sessions.get(id)?.is_connected() {
            continue;
        }
        for _ in 0..8 {
            if sessions.poll(id, Duration::ZERO)? == SessionEvent::Pending {
                break;
            }
        }
    }
    Ok(())
}

fn draw(
    output: &mut impl Write,
    sessions: &SessionManager,
    layout: &WorkbenchLayout,
    tree: &SessionTree,
) -> io::Result<()> {
    let (columns, rows) = terminal::size()?;
    queue!(output, Clear(ClearType::All), MoveTo(0, 0), SetAttribute(Attribute::Bold))?;
    write!(output, " WindTermRust  ")?;
    for tab in layout.tabs() {
        if layout.active_tab() == Some(tab.id()) {
            write!(output, "[{}] ", tab.title())?;
        } else {
            write!(output, " {}  ", tab.title())?;
        }
    }
    queue!(output, SetAttribute(Attribute::Reset), MoveTo(0, 1))?;
    let sidebar = columns.min(24);
    for (index, (depth, item)) in tree.visible().into_iter().enumerate() {
        if index + 2 >= usize::from(rows) {
            break;
        }
        let marker = if item.is_folder() { '+' } else { '-' };
        let indent = "  ".repeat(depth);
        let label = format!("{indent}{marker} {}", item.name());
        queue!(output, MoveTo(0, (index + 2) as u16), Print(truncate(&label, sidebar as usize)))?;
    }
    let Some(tab_id) = layout.active_tab() else {
        output.flush()?;
        return Ok(());
    };
    let tab = layout.tab(tab_id).expect("active tab is present");
    let Some(term) = sessions.get(tab.session()).ok().and_then(|session| session.terminal()) else {
        output.flush()?;
        return Ok(());
    };
    for (index, row) in term.screen().rows().iter().enumerate() {
        let y = index + 2;
        if y >= usize::from(rows) {
            break;
        }
        queue!(output, MoveTo(sidebar, y as u16), Print(truncate(&row.text(), usize::from(columns.saturating_sub(sidebar)))))?;
    }
    queue!(output, MoveTo(0, rows.saturating_sub(1)), Print("Ctrl+] close  Ctrl+Tab next tab  Ctrl+S split  Ctrl+W close tab"))?;
    output.flush()
}

fn truncate(text: &str, width: usize) -> String {
    text.chars().take(width).collect()
}

fn active_session(layout: &WorkbenchLayout) -> Option<SessionId> {
    layout.active_tab().and_then(|id| layout.tab(id).map(|tab| tab.session()))
}

fn activate_next(layout: &mut WorkbenchLayout) {
    let ids: Vec<_> = layout.tabs().map(|tab| tab.id()).collect();
    let Some(active) = layout.active_tab() else { return };
    let Some(index) = ids.iter().position(|id| *id == active) else { return };
    if let Some(next) = ids.get((index + 1) % ids.len()) {
        let _ = layout.activate_tab(*next);
    }
}

fn split_with_next(layout: &mut WorkbenchLayout) {
    let ids: Vec<_> = layout.tabs().map(|tab| tab.id()).collect();
    let Some(active) = layout.active_tab() else { return };
    let Some(next) = ids.into_iter().find(|id| *id != active) else { return };
    let _ = layout.split_active(Direction::Vertical, next);
}

fn close_active(sessions: &mut SessionManager, layout: &mut WorkbenchLayout) -> Result<(), Box<dyn Error>> {
    let Some(tab) = layout.active_tab() else { return Ok(()) };
    let session = layout.tab(tab).map(|tab| tab.session());
    if layout.tabs().len() > 1 {
        layout.close_tab(tab)?;
        if let Some(session) = session {
            if sessions.get(session).is_ok_and(|item| item.state() == SessionState::Running) {
                let _ = sessions.stop(session);
            }
        }
    }
    Ok(())
}

fn resize_active(sessions: &mut SessionManager, layout: &WorkbenchLayout, columns: u16, rows: u16) -> Result<(), Box<dyn Error>> {
    if let Some(id) = active_session(layout) {
        sessions.resize(id, columns.into(), rows.into())?;
    }
    Ok(())
}

fn send_key(sessions: &mut SessionManager, layout: &WorkbenchLayout, key: KeyEvent) -> Result<(), Box<dyn Error>> {
    let Some(id) = active_session(layout) else { return Ok(()) };
    let bytes = match key.code {
        KeyCode::Enter => vec![b'\r'],
        KeyCode::Backspace => vec![127],
        KeyCode::Tab => vec![b'\t'],
        KeyCode::Esc => vec![27],
        KeyCode::Char(ch) if key.modifiers.contains(KeyModifiers::CONTROL) && ch.is_ascii() => vec![ch as u8 & 31],
        KeyCode::Char(ch) => ch.to_string().into_bytes(),
        _ => return Ok(()),
    };
    if sessions.get(id).is_ok_and(|session| session.is_connected()) {
        sessions.send(id, &bytes)?;
    }
    Ok(())
}

fn is_close(key: KeyEvent) -> bool {
    key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char(']'))
}

