use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

fn snapshot(args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_windterm"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/windterm.toml");

#[test]
fn text_prints_visible_grid_only_without_escape_sequences() {
    let out = snapshot(
        &["--snapshot"],
        "\x1b]2;title\x07\x1b[2J\x1b[3;1H中文\x1b[31m!\x1b[8mABC\x1b[0mX".as_bytes(),
    );
    assert!(out.status.success());
    assert!(out.stderr.is_empty());
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "\n\n中文!   X\n");
}

#[test]
fn themed_html_escapes_text_and_can_use_idle_session() {
    let out = snapshot(
        &["--html", "--config", SAMPLE, "--session", "monitor"],
        "\x1b[38;2;8;9;10m<&>界\x1b[8mZ".as_bytes(),
    );
    assert!(out.status.success());
    let page = String::from_utf8(out.stdout).unwrap();
    assert!(page.contains("background:#102331"));
    assert!(page.contains("color:#08090a"));
    assert!(page.contains("1px #5edac1"));
    assert!(page.contains("grid-column:span 2;"));
    assert!(page.contains("&lt;") && page.contains("&amp;") && page.contains("&gt;"));
    assert!(!page.contains(">Z<"));
    assert!(!page.contains('\x1b'));
}

#[test]
fn failures_do_not_echo_arguments_or_produce_snapshots() {
    for args in [
        &["--snapshot", "--session", "unknown-example"][..],
        &["--config", "missing-example"],
        &["--config"],
    ] {
        let output = snapshot(args, b"");
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(
            !String::from_utf8(output.stderr)
                .unwrap()
                .contains("example")
        );
    }
}

#[test]
fn conflicting_modes_and_removed_interactive_mode_are_rejected() {
    for args in [
        &["--connect"][..],
        &["--window", "--gui"],
        &["--html", "--snapshot"],
        &["--snapshot", "--window"],
        &["--html", "--gui"],
        &["--snapshot", "--snapshot"],
        &["--connect", "--html"],
        &["--connect", "--config", SAMPLE, "--session", "monitor"],
    ] {
        let output = snapshot(args, b"");
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
    }
    let profile = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(
        profile.path(),
        "[[sessions]]\nname='test'\nprotocol='shell'\nconnection={program='missing-example'}",
    )
    .unwrap();
    let out = snapshot(
        &["--snapshot", "--config", profile.path().to_str().unwrap()],
        b"still offline",
    );
    assert!(out.status.success());
    assert_eq!(out.stdout, b"still offline\n");
}

#[test]
fn snapshots_never_create_layout_or_log_files_even_when_configured() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    std::fs::write(
        &path,
        "[workbench]\nlayout_file='layout.toml'\n[logging]\nautomatic=true\ndirectory='out'\n",
    )
    .unwrap();
    let out = snapshot(
        &["--snapshot", "--config", path.to_str().unwrap()],
        b"offline",
    );
    assert!(out.status.success());
    assert!(out.stdout == b"offline\n");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}
