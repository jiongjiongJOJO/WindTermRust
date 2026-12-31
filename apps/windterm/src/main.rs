//! Offline VT snapshot utility. No commands are executed and no connections are made.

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

const USAGE: &str = "windterm [--config FILE] [--session NAME] [--html]
Read VT bytes from standard input and print the final viewport.
Use --html for a static, themed snapshot. No transport is opened.";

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
            Some("--html") => html = true,
            Some("--help" | "-h") => {
                println!("{USAGE}");
                return Ok(());
            }
            _ => return Err(USAGE.into()),
        }
    }

    let config = match path {
        Some(path) => Config::load(path)?,
        None => Config::default(),
    };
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
