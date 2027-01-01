#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
//! Desktop by default. Offline conversions and batch transfers require an explicit mode.
mod gui;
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

const USAGE: &str =
    "windterm [--config FILE] [--session NAME] [--window | --gui | --snapshot | --html]
With no mode, open the WindTermRust desktop. --window and --gui are aliases.
Use --snapshot or --html to convert VT bytes from stdin without opening a connection.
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
    let mut snapshot = false;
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
            Some("--html") if !html => html = true,
            Some("--snapshot") if !snapshot => snapshot = true,
            Some("--window" | "--gui") if !window => window = true,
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

    if [snapshot, window, html, modem.is_some()]
        .into_iter()
        .filter(|v| *v)
        .count()
        > 1
        || (size.is_some() && !matches!(modem, Some((_, false, _))))
    {
        return Err(USAGE.into());
    }
    if !snapshot && !html && modem.is_none() {
        return gui::run(path, profile);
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
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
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
