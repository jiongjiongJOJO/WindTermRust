//! Offline VT snapshots and explicitly requested live terminals.

mod desktop;
mod input;
mod live;
mod render;

use std::{
    env,
    error::Error,
    io::{self, BufWriter, IsTerminal, Read, Write},
    path::PathBuf,
    process::ExitCode,
};

use windterm_config::Config;
use windterm_session::SessionState;
use windterm_workbench::{LocalFileBrowser, Modem, TransferState};

const USAGE: &str = "windterm [--config FILE] [--session NAME] [--html | --connect | --gui]
By default read VT bytes from stdin and print the final viewport.
Use --html for a static, themed snapshot.
Use --connect in a terminal to open only the selected session (Ctrl+] closes it).
Use --window with the optional native feature for a desktop window.
Use --gui in a terminal to open the multi-session desktop workbench.
Use --modem x|y|z send|receive FILE [--size BYTES] with a TCP or serial session.";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("windterm: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut args = env::args_os().skip(1);
    let mut path = None;
    let mut profile = None;
    let mut html = false;
    let mut connect = false;
    let mut gui = false;
    let mut window = false;
    let mut modem = None;
    let mut size = None;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--config") if path.is_none() => {
                path = Some(PathBuf::from(args.next().ok_or(USAGE)?));
            }
            Some("--session") if profile.is_none() => {
                profile = Some(
                    args.next()
                        .and_then(|s| s.into_string().ok())
                        .ok_or(USAGE)?,
                );
            }
            Some("--html") if !connect => html = true,
            Some("--connect") if !html && !connect => connect = true,
            Some("--window") if !window => window = true,
            Some("--gui") if !html && !connect && !gui => gui = true,
            Some("--modem") if modem.is_none() => {
                let protocol = match args.next().and_then(|s| s.into_string().ok()).as_deref() {
                    Some("x" | "xmodem") => Modem::Xmodem,
                    Some("y" | "ymodem") => Modem::Ymodem,
                    Some("z" | "zmodem") => Modem::Zmodem,
                    _ => return Err(USAGE.into()),
                };
                let sending = match args.next().and_then(|s| s.into_string().ok()).as_deref() {
                    Some("send") => true,
                    Some("receive") => false,
                    _ => return Err(USAGE.into()),
                };
                modem = Some((protocol, sending, PathBuf::from(args.next().ok_or(USAGE)?)));
            }
            Some("--size") if size.is_none() => {
                size = Some(
                    args.next()
                        .and_then(|s| s.to_str()?.parse::<u64>().ok())
                        .ok_or(USAGE)?,
                );
            }
            Some("--help" | "-h") => {
                println!("{USAGE}");
                return Ok(());
            }
            _ => return Err(USAGE.into()),
        }
    }

    if [gui, window, html, connect, modem.is_some()]
        .into_iter()
        .filter(|v| *v)
        .count()
        > 1
        || (size.is_some() && !matches!(modem, Some((_, false, _))))
    {
        return Err(USAGE.into());
    }
    let config = match path {
        Some(path) => Config::load(path)?,
        None => Config::default(),
    };
    if let Some((protocol, sending, path)) = modem {
        let endpoint = config
            .sessions()
            .iter()
            .find(|p| profile.as_ref().map_or(p.startup, |name| name == &p.name))
            .ok_or("no matching session")?
            .endpoint()?;
        let browser = LocalFileBrowser::new(".")?;
        let mut task = if sending {
            protocol.send(endpoint, &browser, path)?
        } else {
            protocol.receive(endpoint, &browser, path, size)?
        };
        let interactive = io::stdin().is_terminal() && io::stderr().is_terminal();
        let _console = if interactive {
            Some(ModemConsole::enter()?)
        } else {
            None
        };
        loop {
            let progress = task.poll();
            match progress.state {
                TransferState::Succeeded => {
                    eprintln!("Transferred {} bytes", progress.transferred);
                    return Ok(());
                }
                TransferState::Cancelled => return Err("transfer cancelled".into()),
                TransferState::Failed(error) => return Err(error.into()),
                _ => {}
            }
            let wait = std::time::Duration::from_millis(100);
            if interactive {
                use crossterm::event::{self, Event, KeyCode};
                eprint!(
                    "\r{} / {} bytes  Esc cancels   ",
                    progress.transferred, progress.total
                );
                if event::poll(wait)?
                    && matches!(event::read()?, Event::Key(key) if key.code == KeyCode::Esc)
                {
                    task.cancel();
                }
            } else {
                std::thread::sleep(wait);
            }
        }
    }
    if connect {
        return live::run(&config, profile.as_deref());
    }
    if window {
        #[cfg(feature = "native")]
        return desktop::native::run(&config);
        #[cfg(not(feature = "native"))]
        return Err("--window requires the native build feature".into());
    }
    if gui {
        return desktop::run(&config);
    }
    let mut sessions = config.create_sessions()?;
    let id = if let Some(name) = profile {
        let id = sessions.find(&name).ok_or("unknown session")?;
        if sessions.get(id)?.state() == SessionState::Idle {
            sessions.start(id)?;
        }
        sessions.select(id)?;
        id
    } else {
        sessions
            .selected()
            .filter(|&id| {
                sessions
                    .get(id)
                    .is_ok_and(|s| s.state() == SessionState::Running)
            })
            .ok_or("no startup session, specify --session")?
    };

    let mut input = io::stdin().lock();
    if input.is_terminal() {
        return Err(USAGE.into());
    }
    let mut buf = [0; 8192];
    loop {
        match input.read(&mut buf) {
            Ok(0) => break,
            Ok(len) => sessions.feed(id, &buf[..len])?,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error.into()),
        }
    }
    sessions.stop(id)?;
    let terminal = sessions
        .get(id)?
        .terminal()
        .ok_or("session has no screen")?;
    let mut out = BufWriter::new(io::stdout().lock());
    if html {
        render::html(&mut out, terminal, config.theme())?;
    } else {
        render::text(&mut out, terminal)?;
    }
    out.flush()?;
    Ok(())
}

struct ModemConsole;

impl ModemConsole {
    fn enter() -> io::Result<Self> {
        crossterm::terminal::enable_raw_mode()?;
        Ok(Self)
    }
}

impl Drop for ModemConsole {
    fn drop(&mut self) {
        let _ = crossterm::terminal::disable_raw_mode();
        eprintln!();
    }
}
