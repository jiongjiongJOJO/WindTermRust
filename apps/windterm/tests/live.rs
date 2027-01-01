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

fn desktop(root: &std::path::Path) -> Connection {
    Connection::open(
        &Endpoint::Shell {
            program: Some(env!("CARGO_BIN_EXE_windterm").into()),
            args: vec![
                "--gui".into(),
                "--config".into(),
                root.join("gui.toml").into(),
            ],
        },
        TerminalOptions::default(),
    )
    .unwrap()
}

fn scripted_desktop(script: &str, options: &str) -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let program = dir.path().join("fixture");
    fs::write(&program, format!("#!/bin/sh\nset -eu\n{script}\n")).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(
        dir.path().join("gui.toml"),
        format!(
            "{options}\n[[sessions]]\nname='demo'\nprotocol='shell'\nconnection={{program='{}'}}\n",
            program.display()
        ),
    )
    .unwrap();
    let connection = desktop(dir.path());
    (dir, connection)
}

#[test]
fn desktop_preview_is_modal_and_logs_can_be_toggled_with_function_keys_and_mouse() {
    let (dir, mut term) = scripted_desktop(
        r#"
        stty raw -echo
        printf '\033[?2004hready-paste\r\n'
        payload=$(dd bs=1 count=19 2>/dev/null)
        test "$payload" = "$(printf '\033[200~one\ntwo\033[201~')"
        printf 'received-once\r\n'
        read -r rest
        "#,
        "[workbench]\nquick_bar=['log','search']\n[logging]\nautomatic=true\ndirectory='out'",
    );
    wait_for(&mut term, Some(b"ready-paste"));
    term.send(b"\x1b[200~cancel\nthis\x1b[201~").unwrap();
    wait_for(&mut term, Some(b"Paste preview  1/2"));
    term.send(b"\x1b").unwrap();
    wait_for(&mut term, Some(b"Ctrl+E files"));
    term.send(b"\x1bOP").unwrap(); // F1
    wait_for(&mut term, Some(b"Logging stopped"));
    term.send(b"\x1b[<0;2;2M").unwrap(); // first quick-bar button
    wait_for(&mut term, Some(b"[REC]"));
    term.send(b"\x1b[200~one\ntwo\x1b[201~").unwrap();
    wait_for(&mut term, Some(b"Paste preview  1/2"));
    term.send(b"\r").unwrap();
    wait_for(&mut term, Some(b"received-once"));
    term.send(&[29]).unwrap();
    wait_for(&mut term, None);
    let mut logs: Vec<_> = fs::read_dir(dir.path().join("out"))
        .unwrap()
        .map(|entry| fs::read_to_string(entry.unwrap().path().join("00000001.log")).unwrap())
        .collect();
    logs.sort();
    assert!(logs == ["ready-paste\n", "received-once\n"]);
}

#[test]
fn desktop_find_jumps_to_history_and_outline_folds_without_losing_matches() {
    let (_dir, mut term) = scripted_desktop(
        r#"
        printf '$ build\nneedle A\nneedle B\n\n$ next\n'
        i=0
        while [ "$i" -lt 30 ]; do printf 'line %s\n' "$i"; i=$((i+1)); done
        printf 'done-stream\n'
        read -r rest
        "#,
        "[workbench]\nquick_bar=['outline','timestamps','fold']",
    );
    wait_for(&mut term, Some(b"done-stream"));
    term.send(b"\x1bOP").unwrap();
    wait_for(&mut term, Some(b"Outline 1/2"));
    term.send(b" ").unwrap();
    wait_for(&mut term, Some(b"> + 1  $ build"));
    term.send(b"\r").unwrap();
    wait_for(&mut term, Some(b"[+2]"));
    term.send(b"\x06needle").unwrap();
    wait_for(&mut term, Some(b"Find 1/2  needle"));
    term.send(b"\x1b[B").unwrap();
    wait_for(&mut term, Some(b"Find 2/2  needle"));
    term.send(b"\r").unwrap();
    wait_for(&mut term, Some(b"Esc live"));
    term.send(b"\x1bOQ").unwrap();
    let timed = wait_for(&mut term, Some(b"Esc live"));
    assert!(
        timed
            .windows(8)
            .any(|s| s[2] == b':' && s[5] == b':' && s[0].is_ascii_digit())
    );
    term.send(b"\x1b").unwrap();
    wait_for(&mut term, Some(b"done-stream"));
    term.send(&[29]).unwrap();
    wait_for(&mut term, None);
}

#[test]
fn desktop_snapshots_changes_before_exit_and_ignores_a_broken_layout() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("gui.toml"),
        r#"
        [workbench]
        layout_file = "state/layout.toml"
        [[sessions]]
        name = "first"
        protocol = "tcp"
        [[sessions]]
        name = "second"
        protocol = "tcp"
        [[sessions]]
        name = "third"
        protocol = "tcp"
    "#,
    )
    .unwrap();
    let mut term = desktop(root);
    wait_for(&mut term, Some(b"[third]"));
    term.send(&[23]).unwrap(); // close tab
    wait_for(&mut term, Some(b"[first]"));
    term.send(&[19]).unwrap(); // vertical split
    wait_for(&mut term, Some(b"[second]"));
    drop(term); // no orderly quit
    let mut term = desktop(root);
    let restored = wait_for(&mut term, Some(b"Ctrl+E files"));
    assert!(restored.windows(8).any(|s| s == b"[second]"));
    assert!(!restored.windows(7).any(|s| s == b" third "));
    term.send(b"\x1b[18~").unwrap(); // F7 switches pane
    wait_for(&mut term, Some(b"[first]"));
    term.send(&[29]).unwrap();
    wait_for(&mut term, None);
    let path = root.join("state/layout.toml");
    fs::write(&path, "version = ").unwrap();
    let mut term = desktop(root);
    wait_for(&mut term, Some(b"Invalid layout"));
    term.send(&[29]).unwrap();
    wait_for(&mut term, None);
    assert!(fs::read_to_string(&path).unwrap() == "version = ");
}

#[test]
fn connect_automatic_logging_creates_only_bounded_output_segments() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("config.toml");
    let program = dir.path().join("fixture");
    fs::write(&program, "#!/bin/sh\nprintf 'one\\ntwo\\nend\\n'\n").unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(
        &file,
        format!(
            r#"
        [logging]
        automatic = true
        directory = "out"
        max_bytes = 4
        keep_files = 2
        [[sessions]]
        name = "demo"
        protocol = "shell"
        connection = {{program = '{}'}}
    "#,
            program.display()
        ),
    )
    .unwrap();
    let mut term = Connection::open(
        &Endpoint::Shell {
            program: Some(env!("CARGO_BIN_EXE_windterm").into()),
            args: vec!["--config".into(), file.into(), "--connect".into()],
        },
        TerminalOptions::default(),
    )
    .unwrap();
    wait_for(&mut term, None);
    let log = fs::read_dir(dir.path().join("out"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert_eq!(fs::read_dir(&log).unwrap().count(), 2);
    assert!(fs::read(log.join("00000002.log")).unwrap() == b"two\n");
    assert!(fs::read(log.join("00000003.log")).unwrap() == b"end\n");
}
