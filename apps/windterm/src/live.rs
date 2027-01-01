//! Interactive terminal frontend. Render the parsed viewport, never forward
//! arbitrary control sequences from the peer to the outer terminal.
use std::{
    error::Error,
    io::{self, BufWriter, IsTerminal, Write},
    ops::Range,
    time::Duration,
};

use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{
        self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
        Event,
    },
    execute, queue,
    style::{Attribute, Color, Print, SetAttribute, SetBackgroundColor, SetForegroundColor},
    terminal::{self, DisableLineWrap, EnableLineWrap, EnterAlternateScreen, LeaveAlternateScreen},
};
use windterm_config::{Config, Theme};
use windterm_protocol::{Error as ChannelError, Protocol};
use windterm_session::{SessionError, SessionEvent};
use windterm_terminal::{MouseTracking, Rgb, Terminal};

use crate::input::{self, Input};

struct Console {
    mouse: bool,
}

impl Console {
    fn enter() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        let console = Self { mouse: false };
        execute!(
            io::stdout(),
            EnterAlternateScreen,
            DisableLineWrap,
            EnableBracketedPaste
        )?;
        Ok(console)
    }

    fn capture_mouse(&mut self, enable: bool) -> io::Result<()> {
        if enable != self.mouse {
            self.mouse = enable;
            if enable {
                execute!(io::stdout(), EnableMouseCapture)?;
            } else {
                execute!(io::stdout(), DisableMouseCapture)?;
            }
        }
        Ok(())
    }
}

impl Drop for Console {
    fn drop(&mut self) {
        let _ = self.capture_mouse(false);
        let _ = execute!(
            io::stdout(),
            SetAttribute(Attribute::Reset),
            Show,
            DisableBracketedPaste,
            EnableLineWrap,
            LeaveAlternateScreen
        );
        let _ = terminal::disable_raw_mode();
    }
}

fn color(Rgb(r, g, b): Rgb) -> Color {
    Color::Rgb { r, g, b }
}

fn draw(
    out: &mut impl Write,
    term: &Terminal,
    theme: &Theme,
    rows: Range<usize>,
) -> io::Result<()> {
    let screen = term.screen();
    queue!(out, Hide)?;
    let mut current = None;
    for y in rows {
        queue!(out, MoveTo(0, y as u16))?;
        for cell in screen.rows()[y].cells() {
            let style = cell.style;
            if current != Some(style) {
                let resolved = theme.resolve(style);
                queue!(
                    out,
                    SetAttribute(Attribute::Reset),
                    SetForegroundColor(color(resolved.foreground)),
                    SetBackgroundColor(color(resolved.background))
                )?;
                for (enabled, attribute) in [
                    (style.bold, Attribute::Bold),
                    (style.dim, Attribute::Dim),
                    (style.italic, Attribute::Italic),
                    (style.underline, Attribute::Underlined),
                    (style.strikethrough, Attribute::CrossedOut),
                ] {
                    if enabled {
                        queue!(out, SetAttribute(attribute))?;
                    }
                }
                current = Some(style);
            }
            queue!(out, Print(cell.visible_text()))?;
        }
    }
    if term.modes().cursor_visible {
        let pos = screen.cursor();
        queue!(out, MoveTo(pos.column as u16, pos.row as u16), Show)?;
    }
    out.flush()
}

pub fn run(config: &Config, name: Option<&str>) -> Result<(), Box<dyn Error>> {
    let profile = match name {
        Some(name) => config
            .sessions()
            .iter()
            .find(|p| p.name == name)
            .ok_or("unknown session")?,
        None => config
            .sessions()
            .iter()
            .find(|p| p.startup)
            .ok_or("no startup session, specify --session")?,
    };
    let endpoint = profile.endpoint()?;
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("--connect requires an interactive terminal".into());
    }

    let mut sessions = config.create_profiles()?;
    let id = sessions.find(&profile.name).ok_or("unknown session")?;
    sessions.select(id)?;
    let (cols, rows) = terminal::size()?;
    sessions.resize(id, cols.into(), rows.into())?;
    sessions.connect(id, &endpoint)?;
    if config.auto_log() {
        sessions
            .start_logging(id, &config.log_directory(), config.log_limits())
            .map_err(|_| "cannot start session log")?;
    }

    let mut console = Console::enter()?;
    let mut out = BufWriter::new(io::stdout());
    let telnet = profile.protocol == Protocol::Telnet;
    let mut pending: Option<Vec<u8>> = None;
    loop {
        // Limit work per pass in both directions so neither input nor drawing
        // can be starved by a continuously active channel.
        let mut exit = None;
        for _ in 0..16 {
            match sessions.poll(id, Duration::ZERO)? {
                SessionEvent::Pending => break,
                SessionEvent::Output(_) => continue,
                SessionEvent::Closed(code) => {
                    exit = Some(code.unwrap_or(0));
                    break;
                }
            }
        }
        let dirty = sessions.take_dirty_rows(id)?;
        let term = sessions
            .get(id)?
            .terminal()
            .ok_or("session has no screen")?;
        let modes = term.modes();
        console.capture_mouse(modes.mouse != MouseTracking::Off)?;
        if let Some(rows) = dirty {
            draw(&mut out, term, config.theme(), rows)?;
        }
        // Even a process that exits in the same pass gets a final frame.
        if let Some(code) = exit {
            if sessions.get(id)?.log_failed() {
                return Err("session log write failed".into());
            }
            if code != 0 {
                return Err(format!("terminal process exited with status {code}").into());
            }
            return Ok(());
        }
        for index in 0..64 {
            if let Some(bytes) = pending.take() {
                match sessions.send(id, &bytes) {
                    Err(SessionError::Channel(ChannelError::Busy)) => {
                        pending = Some(bytes);
                        std::thread::sleep(Duration::from_millis(2));
                        break;
                    }
                    result => result?,
                }
            }
            let wait = if index == 0 {
                Duration::from_millis(8)
            } else {
                Duration::ZERO
            };
            if !event::poll(wait)? {
                break;
            }
            let input = match event::read()? {
                Event::Key(key) => input::key(key, modes, telnet),
                Event::Mouse(mouse) => input::mouse(mouse, modes),
                Event::Paste(text) => Input::Send(input::paste(&text, modes)),
                Event::Resize(cols, rows) if cols != 0 && rows != 0 => {
                    sessions.resize(id, cols.into(), rows.into())?;
                    break;
                }
                _ => Input::Ignore,
            };
            match input {
                Input::Send(bytes) => pending = Some(bytes),
                Input::Disconnect if sessions.get(id)?.log_failed() => {
                    return Err("session log write failed".into());
                }
                Input::Disconnect => return Ok(()),
                Input::Ignore => (),
            }
        }
    }
}
