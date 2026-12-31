//! Run the real CLI inside another PTY with deterministic local programs.
#![cfg(unix)]

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    time::{Duration, Instant},
};
use windterm_protocol::{Connection, Endpoint, Event};
use windterm_terminal::TerminalOptions;

fn start(script: &str) -> (tempfile::TempDir, Connection) {
    let tmp = tempfile::tempdir().unwrap();
    let program = tmp.path().join("terminal fixture");
    fs::write(&program, format!("#!/bin/sh\nset -eu\n{script}\n")).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
    let settings = tmp.path().join("live.toml");
    fs::write(
        &settings,
        format!(
            r#"
        [[sessions]]
        name = "other"
        protocol = "tcp"
        [[sessions]]
        name = "selected"
        protocol = "shell"
        startup = false
        connection = {{ program = '{}' }}
    "#,
            program.display()
        ),
    )
    .unwrap();
    let endpoint = Endpoint::Shell {
        program: Some(env!("CARGO_BIN_EXE_windterm").into()),
        args: vec![
            "--config".into(),
            settings.into(),
            "--session".into(),
            "selected".into(),
            "--connect".into(),
        ],
    };
    let terminal = Connection::open(&endpoint, TerminalOptions::default()).unwrap();
    (tmp, terminal)
}

// Do not dump process output on timeout or an unexpected exit.
fn wait_for(terminal: &mut Connection, marker: Option<&[u8]>) -> Vec<u8> {
    let mut bytes = Vec::new();
    let start = Instant::now();
    loop {
        assert!(start.elapsed() < Duration::from_secs(5), "CLI deadline");
        match terminal.poll(Duration::from_millis(40)).unwrap() {
            Event::Pending => (),
            Event::Data(data) => {
                bytes.extend(data);
                if marker.is_some_and(|s| bytes.windows(s.len()).any(|w| w == s)) {
                    return bytes;
                }
            }
            Event::Closed(code) => {
                assert_eq!(code, Some(0));
                assert!(marker.is_none(), "missing terminal update");
                return bytes;
            }
        }
    }
}

#[test]
fn selected_session_tracks_outer_size_input_modes_and_disconnect() {
    let (_tmp, mut terminal) = start(
        r#"
        stty -echo
        printf '\033[?1hready-one\n'
        read -r first
        test "$first" = "$(printf '\033OA')"
        printf 'ready-two\n'
        while [ "$(stty size)" != '37 105' ]; do sleep 0.02; done
        printf 'resized-ok\n'
        read -r final
    "#,
    );
    let frame = wait_for(&mut terminal, Some(b"ready-one"));
    assert!(frame.windows(8).any(|w| w == b"\x1b[?1049h"));
    terminal.send(b"\x1b[A\r").unwrap();
    wait_for(&mut terminal, Some(b"ready-two"));
    terminal
        .resize(TerminalOptions::new(105, 37, 0).unwrap())
        .unwrap();
    wait_for(&mut terminal, Some(b"resized-ok"));
    terminal.send(&[29]).unwrap();
    let end = wait_for(&mut terminal, None);
    assert!(end.windows(8).any(|w| w == b"\x1b[?1049l"));
}

#[test]
fn final_frame_is_drawn_and_osc_is_not_forwarded() {
    let (_tmp, mut terminal) = start(r#"printf '\033]2;never-forward-this\007final-frame\n'"#);
    let output = wait_for(&mut terminal, None);
    assert!(output.windows(11).any(|w| w == b"final-frame"));
    assert!(!output.windows(18).any(|w| w == b"never-forward-this"));
}
