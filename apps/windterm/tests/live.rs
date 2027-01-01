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
#[track_caller]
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

#[test]
fn desktop_explorer_navigates_and_copies_both_ways_after_terminal_exits() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("local")).unwrap();
    fs::create_dir(root.join("remote")).unwrap();
    fs::write(root.join("local/send me"), b"upload").unwrap();
    fs::write(root.join("remote/take me"), b"download").unwrap();
    fs::write(
        root.join("gui.toml"),
        r#"
        [[sessions]]
        name = "files"
        protocol = "sftp"
        connection = { host = "example.invalid" }
    "#,
    )
    .unwrap();

    // Only the child sees the fixture client. The interactive instance exits
    // at once, while the separate batch instances service the panel.
    let client = root.join("sftp");
    fs::write(
        &client,
        r#"#!/bin/sh
set -eu
case " $* " in *" -b - "*) ;; *) exit 0 ;; esac
IFS= read -r line
first=$(printf '%s' "$line" | cut -d "'" -f 2)
second=$(printf '%s' "$line" | cut -d "'" -f 4)
cd ../remote
case "$line" in
  '@cd '*)
    IFS= read -r list
    test "$list" = '@ls -lan'
    case "$first" in
      .) echo 'drwxr-xr-x ? 1 1 0 Jan  1 10:00 folder'
         if test -f 'send me'; then echo '-rw-r--r-- ? 1 1 6 Jan  1 10:00 send me'; fi ;;
      ./folder) echo '-rw-r--r-- ? 1 1 8 Jan  1 10:00 take me' ;;
      *) exit 1 ;;
    esac ;;
  '@put '*) cp "$first" "$second"
            IFS= read -r list
            echo "-rw-r--r-- ? 1 1 6 Jan  1 10:00 $second" ;;
  '@ln '*) ln "$first" "$second" ;;
  'rm '*) rm "$first" ;;
  '@get '*) test "$first" = './folder/take me'
            cp 'take me' "$second" ;;
  *) exit 1 ;;
esac
"#,
    )
    .unwrap();
    fs::set_permissions(&client, fs::Permissions::from_mode(0o700)).unwrap();
    let endpoint = Endpoint::Shell {
        program: Some("/bin/sh".into()),
        args: vec![
            "-c".into(),
            r#"cd "$1/local" && PATH="$1:$PATH" exec "$2" --config ../gui.toml --gui"#.into(),
            "fixture".into(),
            root.into(),
            env!("CARGO_BIN_EXE_windterm").into(),
        ],
    };
    let mut terminal = Connection::open(&endpoint, TerminalOptions::default()).unwrap();
    wait_for(&mut terminal, Some(b"Ctrl+E files"));
    terminal.send(&[5]).unwrap();
    wait_for(&mut terminal, Some(b"folder/"));
    terminal.send(b"c").unwrap();
    wait_for(&mut terminal, Some(b"Upload complete  6 / 6 bytes"));
    assert!(fs::read(root.join("remote/send me")).unwrap() == b"upload");
    assert_eq!(fs::read_dir(root.join("remote")).unwrap().count(), 2);
    terminal.send(b"\t\r").unwrap();
    wait_for(&mut terminal, Some(b"take me"));
    terminal.send(b"c").unwrap();
    wait_for(&mut terminal, Some(b"Download complete  8 / 8 bytes"));
    assert!(fs::read(root.join("local/take me")).unwrap() == b"download");
    terminal.send(b"c").unwrap();
    wait_for(&mut terminal, Some(b"destination already exists"));
    terminal.send(&[27]).unwrap();
    wait_for(&mut terminal, Some(b"Ctrl+E files"));
    terminal.send(&[29]).unwrap();
    wait_for(&mut terminal, None);
}
