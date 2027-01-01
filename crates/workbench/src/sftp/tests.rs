use super::*;
#[cfg(unix)]
use crate::{LocalFileBrowser, TransferState};
#[cfg(unix)]
use std::fs;

#[test]
fn listing_keeps_names_and_types_without_interpreting_paths() {
    let entries = parse_listing(
        Path::new("root"),
        concat!(
            "drwxr-xr-x    ? 1   1    0 Jan  1 00:00 .\n",
            "drwxr-xr-x    ? 1   1    0 Jan  1 00:00 ..\n",
            "lrwxr-xr-x    ? 1   1    4 Jan  1 00:00 z\n",
            "-rw-r--r--    1 1   1    4294967300 Jan  1  2025 a 雪 \r\n",
            "drwxr-xr-x    ? 1   1    0 Jan  1 00:00 B\n",
            "-rw-r--r--    ? 1   1    0 Jan  1 00:00   file \n",
        )
        .as_bytes(),
    )
    .unwrap();
    assert_eq!(entries.len(), 4);
    assert_eq!(entries[0].name(), "  file ");
    assert_eq!(entries[1].path(), Path::new("root").join("a 雪 "));
    assert_eq!(entries[1].size(), 4294967300);
    assert_eq!(entries[2].kind(), FileKind::Directory);
    assert_eq!(entries[3].kind(), FileKind::Symlink);
    for name in [
        "../file",
        "/file",
        "dir\\file",
        "line\nbreak",
        "\x1b[2J",
        "",
    ] {
        let row = format!("-rw-r--r--    ? 1 1 10 Feb  2 00:00 {name}\n");
        assert_eq!(
            parse_listing(Path::new("."), row.as_bytes()),
            Err(FileBrowserError::InvalidListing)
        );
    }
    assert_eq!(
        parse_listing(Path::new("."), &[255]),
        Err(FileBrowserError::InvalidListing)
    );
    assert!(parse_listing(Path::new("."), b"").unwrap().is_empty());
}

#[test]
fn batch_input_is_bounded_literal_and_noninteractive() {
    let endpoint = Endpoint::Sftp {
        host: "::1".into(),
        port: Some(2200),
    };
    let list = |path: &str| {
        RemoteSftpCommand::build(
            &endpoint,
            RemoteSftpOperation::List {
                remote: path.into(),
            },
        )
    };
    for invalid in [
        "",
        "dir\n!bad",
        "a\0",
        "dir\rnext",
        "a\tb",
        &"x".repeat(2048),
    ] {
        assert!(matches!(list(invalid), Err(FileBrowserError::InvalidPath)));
    }
    let command = list("-dir 'quoted' [*]").unwrap();
    assert!(
        command
            .args()
            .windows(2)
            .any(|pair| pair[0] == "-b" && pair[1] == "-")
    );
    assert!(command.args().last().unwrap() == "[::1]");
    assert_eq!(
        command.script(),
        b"@cd './-dir \\'quoted\\' [*]'\n@ls -lan\n"
    );
    assert!(!format!("{command:?}").contains("quoted"));
}

// Optional OpenSSH interoperability check, using only the local subsystem
// executable and two temporary directories, without a network connection.
#[test]
#[cfg(unix)]
fn openssh_local_round_trip() {
    let Some(server) = std::env::var_os("WINDTERM_TEST_SFTP_SERVER") else {
        return;
    };
    let client = SftpClient {
        method: TransferMethod::Sftp,
        program: "sftp".into(),
        args: vec!["-q".into(), "-D".into(), server, "-b".into(), "-".into()],
    };
    let local = tempfile::tempdir().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let browser = LocalFileBrowser::new(local.path()).unwrap();
    let dir = remote.path().join("sub 'folder' [1]");
    fs::create_dir(&dir).unwrap();
    let content: Vec<_> = (0..=255).cycle().take(1024 * 1024 + 9).collect();
    for (name, data) in [
        ("-weird '*?[]' \"测试\".bin", &content[..]),
        (" empty ", &[]),
        (".hidden", &content[..4]),
    ] {
        let dest = dir.join(name);
        browser.create_file(name, data).unwrap();
        let mut task = client.upload(&browser, name, &dest).unwrap();
        assert_eq!(task.wait().state, TransferState::Succeeded);
        assert_eq!(task.poll().transferred, data.len() as u64);
        assert!(fs::read(&dest).unwrap() == data);
        let entries = client.list(&dir).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path(), dest);
        let mut task = client.download(&browser, &entries[0], "copy").unwrap();
        assert_eq!(task.wait().state, TransferState::Succeeded);
        assert_eq!(task.poll().transferred, data.len() as u64);
        assert!(fs::read(local.path().join("copy")).unwrap() == data);
        browser.delete("copy").unwrap();
        if !local.path().join("another").exists() {
            browser.create_file("another", b"new").unwrap();
        }
        let conflict = client.upload(&browser, "another", &dest).unwrap().wait();
        assert!(matches!(conflict.state, TransferState::Failed(_)));
        assert!(fs::read(&dest).unwrap() == data);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_file(&dest).unwrap();
    }
}

#[cfg(unix)]
fn fixture(body: &str) -> SftpClient {
    SftpClient {
        method: TransferMethod::Sftp,
        program: "/bin/sh".into(),
        args: vec![
            "-c".into(),
            format!(
                r#"
            set -eu
            IFS= read -r line
            first=$(printf '%s' "$line" | cut -d "'" -f 2)
            second=$(printf '%s' "$line" | cut -d "'" -f 4)
            {body}
        "#
            )
            .into(),
        ],
    }
}

#[cfg(unix)]
fn wait_until(mut condition: impl FnMut() -> bool) {
    let start = Instant::now();
    while !condition() {
        assert!(start.elapsed() < Duration::from_secs(5));
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
#[cfg(unix)]
fn cancelled_or_failed_download_never_publishes_a_partial_file() {
    let root = tempfile::tempdir().unwrap();
    let browser = LocalFileBrowser::new(root.path()).unwrap();
    let entry = FileEntry::remote(Path::new("."), "file", FileKind::File, 8);
    let slow = fixture(r#"printf 'part' > "$second"; sleep 20"#);
    let mut task = slow.download(&browser, &entry, "copy").unwrap();
    wait_until(|| task.poll().transferred == 4);
    assert!(!root.path().join("copy").exists());
    task.cancel();
    assert_eq!(task.wait().state, TransferState::Cancelled);
    assert!(browser.list().unwrap().is_empty());

    let fail = fixture(r#"printf 'part' > "$second"; echo 'internal details' >&2; exit 1"#);
    let mut task = fail.download(&browser, &entry, "copy").unwrap();
    assert_eq!(
        task.wait().state,
        TransferState::Failed(FileBrowserError::SftpFailed)
    );
    let short = fixture(r#"printf 'part' > "$second""#);
    let mut task = short.download(&browser, &entry, "copy").unwrap();
    assert_eq!(
        task.wait().state,
        TransferState::Failed(FileBrowserError::SizeMismatch)
    );
    assert!(browser.list().unwrap().is_empty());
}

#[test]
#[cfg(unix)]
fn download_checks_the_root_and_never_replaces_a_racing_destination() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let browser = LocalFileBrowser::new(root.path()).unwrap();
    let entry = FileEntry::remote(Path::new("."), "file", FileKind::File, 4);
    std::os::unix::fs::symlink(outside.path(), root.path().join("link")).unwrap();
    let client = fixture(r#"printf 'part' > "$second"; sleep 0.2"#);
    assert!(matches!(
        client.download(&browser, &entry, "link/copy"),
        Err(FileBrowserError::OutsideRoot)
    ));
    assert!(matches!(
        client.download(&browser, &entry, "../copy"),
        Err(FileBrowserError::OutsideRoot)
    ));
    assert!(matches!(
        client.upload(&browser, "link", "remote"),
        Err(FileBrowserError::OutsideRoot)
    ));
    let mut task = client.download(&browser, &entry, "copy").unwrap();
    wait_until(|| task.poll().transferred == 4);
    browser.create_file("copy", b"existing").unwrap();
    assert_eq!(
        task.wait().state,
        TransferState::Failed(FileBrowserError::AlreadyExists)
    );
    assert!(fs::read(root.path().join("copy")).unwrap() == b"existing");
    assert_eq!(browser.list().unwrap().len(), 2);
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
}

#[test]
#[cfg(unix)]
fn upload_rechecks_the_selected_file_and_requires_a_listable_name() {
    let root = tempfile::tempdir().unwrap();
    let browser = LocalFileBrowser::new(root.path()).unwrap();
    browser.create_file("data", b"data").unwrap();
    let selected = browser.create_file("selection", b"old").unwrap();
    browser.delete("selection").unwrap();
    std::os::unix::fs::symlink("data", selected.path()).unwrap();

    let client = fixture("exit 1");
    assert!(matches!(
        client.upload(&browser, selected.path(), "./out"),
        Err(FileBrowserError::NotFile)
    ));
    assert!(matches!(
        client.upload(&browser, "data", r"./a\b"),
        Err(FileBrowserError::InvalidPath)
    ));
}

#[test]
#[cfg(unix)]
fn cancelling_and_dropping_uploads_removes_remote_staging_files() {
    let local = tempfile::tempdir().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let browser = LocalFileBrowser::new(local.path()).unwrap();
    browser.create_file("data", b"12345678").unwrap();
    let dest = remote.path().join("out");
    let count = || fs::read_dir(remote.path()).unwrap().count();
    let slow = fixture(
        r#"
        case "$line" in
            '@put '*) printf 'part' > "$second"; sleep 20 ;;
            'rm '*) rm "$first" ;;
            *) exit 1 ;;
        esac
    "#,
    );
    let mut task = slow.upload(&browser, "data", &dest).unwrap();
    wait_until(|| count() == 1);
    assert!(!dest.exists());
    task.cancel();
    assert_eq!(task.wait().state, TransferState::Cancelled);
    assert_eq!(count(), 0);
    let task = slow.upload(&browser, "data", &dest).unwrap();
    wait_until(|| count() == 1);
    drop(task);
    assert_eq!(count(), 0);
    let fail = fixture(
        r#"
        case "$line" in
            '@put '*) printf 'part' > "$second"; exit 1 ;;
            'rm '*) rm "$first" ;;
            *) exit 1 ;;
        esac
    "#,
    );
    let mut task = fail.upload(&browser, "data", &dest).unwrap();
    assert_eq!(
        task.wait().state,
        TransferState::Failed(FileBrowserError::SftpFailed)
    );
    assert_eq!(count(), 0);
}

#[test]
#[cfg(unix)]
fn short_upload_is_not_published_and_cleanup_errors_are_visible() {
    let local = tempfile::tempdir().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let browser = LocalFileBrowser::new(local.path()).unwrap();
    browser.create_file("data", b"12345678").unwrap();
    let dest = remote.path().join("out");
    let client = fixture(
        r#"
        case "$line" in
            '@put '*) printf 'part' > "$second"
                      echo "-rw-r--r-- ? 1 1 4 Jan  1 10:00 $second" ;;
            '@ln '*) ln "$first" "$second" ;;
            'rm '*) rm "$first" ;;
            *) exit 1 ;;
        esac
    "#,
    );
    let result = client.upload(&browser, "data", &dest).unwrap().wait();
    assert_eq!(
        result.state,
        TransferState::Failed(FileBrowserError::SizeMismatch)
    );
    assert_eq!(fs::read_dir(remote.path()).unwrap().count(), 0);

    let disconnected = fixture(
        r#"
        case "$line" in
            '@put '*) printf 'part' > "$second" ;;
        esac
        exit 1
    "#,
    );
    let result = disconnected.upload(&browser, "data", &dest).unwrap().wait();
    assert_eq!(
        result.state,
        TransferState::Failed(FileBrowserError::CleanupFailed)
    );
    assert!(!dest.exists());
    assert_eq!(fs::read_dir(remote.path()).unwrap().count(), 1);
}

#[test]
#[cfg(unix)]
fn panel_keeps_last_good_listing_and_cancels_a_stalled_request() {
    use crate::{ExplorerAction::*, ExplorerPanel, ExplorerSide};
    let client = fixture(
        r#"
        case "$first" in
            .) echo 'drwxr-xr-x ? 1 1 0 Feb 12 08:00 broken'
               echo 'drwxr-xr-x ? 1 1 0 Feb 12 08:00 slow' ;;
            ./broken) echo 'unexpected response'; exit 1 ;;
            ./slow) sleep 20 ;;
            *) exit 1 ;;
        esac
    "#,
    );
    let local = tempfile::tempdir().unwrap();
    let mut panel =
        ExplorerPanel::new(LocalFileBrowser::new(local.path()).unwrap(), Some(client)).unwrap();
    let settle = |panel: &mut ExplorerPanel| {
        wait_until(|| {
            panel.poll();
            !panel.is_busy()
        })
    };
    settle(&mut panel);
    panel.handle(SwitchSide).unwrap();
    assert_eq!(panel.side(), ExplorerSide::Remote);
    panel.handle(Enter).unwrap();
    assert_eq!(panel.handle(Refresh), Err(FileBrowserError::Busy));
    settle(&mut panel);
    assert_eq!(panel.error(), Some(FileBrowserError::SftpFailed));
    assert_eq!(panel.directory(panel.side()), Path::new("."));
    assert_eq!(panel.entries(panel.side()).len(), 2);
    panel.handle(Move(1)).unwrap();
    panel.handle(Enter).unwrap();
    panel.handle(Cancel).unwrap();
    settle(&mut panel);
    assert_eq!(panel.error(), Some(FileBrowserError::Cancelled));
    assert_eq!(panel.selection(panel.side()), Some(1));
    panel.handle(Refresh).unwrap();
    settle(&mut panel);
    assert_eq!(panel.selection(panel.side()), Some(1));
    assert_eq!(panel.error(), None);
}

#[test]
#[cfg(unix)]
fn listing_size_and_runtime_are_bounded() {
    let large = fixture("head -c 8388609 /dev/zero");
    assert_eq!(large.list("."), Err(FileBrowserError::ListingTooLarge));
    let slow = fixture("sleep 20");
    let command = slow
        .command(RemoteSftpOperation::List { remote: ".".into() })
        .unwrap();
    assert_eq!(
        command.run(Some(Duration::from_millis(100)), || Ok(())),
        Err(FileBrowserError::Io(io::ErrorKind::TimedOut))
    );
}

#[test]
#[cfg(unix)]
fn upload_progress_uses_confirmed_remote_bytes() {
    let local = tempfile::tempdir().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let browser = LocalFileBrowser::new(local.path()).unwrap();
    browser.create_file("input", b"12345678").unwrap();
    let client = fixture(
        r#"
        case "$line" in
            '@put '*) printf 'part' > "$second"; sleep 20 ;;
            '@ls '*) test -f "$first"
                     echo "-rw-r--r-- ? 1 1 4 Jan  1 10:00 $first" ;;
            'rm '*) rm "$first" ;;
            *) exit 1 ;;
        esac
    "#,
    );
    let mut task = client
        .upload(&browser, "input", remote.path().join("dest"))
        .unwrap();
    wait_until(|| task.poll().transferred == 4);
    assert_eq!(task.poll().total, 8);
    task.cancel();
    assert_eq!(task.wait().state, TransferState::Cancelled);
    assert_eq!(fs::read_dir(remote.path()).unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn openssh_recursive_and_scp_round_trip() {
    use crate::{ConflictPolicy, TransferDirection::*};
    use std::os::unix::fs::symlink;
    let Some(server) = std::env::var_os("WINDTERM_TEST_SFTP_SERVER") else {
        return;
    };
    for method in [TransferMethod::Sftp, TransferMethod::Scp] {
        let client = SftpClient {
            program: "sftp".into(),
            args: vec![
                "-q".into(),
                "-D".into(),
                server.clone(),
                "-b".into(),
                "-".into(),
                "localhost".into(),
            ],
            method,
        };
        let local = tempfile::tempdir().unwrap();
        let remote = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        let browser = LocalFileBrowser::new(local.path()).unwrap();
        browser.create_dir("dir").unwrap();
        browser.create_dir("dir/empty").unwrap();
        browser.create_file("dir/.dot", b"").unwrap();
        let name = "dir/子 [a]*?.bin";
        let content: Vec<u8> = (0..=255).cycle().take(65537).collect();
        browser.create_file(name, &content).unwrap();
        browser.create_file("-extra", b"ok").unwrap();
        symlink(local.path(), local.path().join("dir/loop")).unwrap();
        let task = |policy| {
            client
                .copy_selection(
                    &browser,
                    remote.path(),
                    Upload,
                    browser.list().unwrap(),
                    policy,
                )
                .unwrap()
                .wait()
        };
        let result = task(ConflictPolicy::Fail);
        assert_eq!(result.state, TransferState::Succeeded, "{method:?}");
        assert_eq!((result.transferred, result.total), (65539, 65539));
        assert!(!remote.path().join("dir/loop").exists());
        assert_eq!(
            task(ConflictPolicy::Fail).state,
            TransferState::Failed(FileBrowserError::AlreadyExists)
        );
        assert_eq!(task(ConflictPolicy::Skip).total, 0);
        let out = LocalFileBrowser::new(output.path()).unwrap();
        let result = client
            .copy_selection(
                &out,
                remote.path(),
                Download,
                client.list(remote.path()).unwrap(),
                ConflictPolicy::Fail,
            )
            .unwrap()
            .wait();
        assert_eq!(result.state, TransferState::Succeeded, "{method:?}");
        assert_eq!(result.total, 65539);
        assert!(output.path().join("dir/empty").is_dir());
        assert!(output.path().join("dir/.dot").is_file());
        assert!(fs::read(output.path().join(name)).unwrap() == content);
        assert_eq!(
            task(ConflictPolicy::KeepBoth).state,
            TransferState::Succeeded
        );
        assert!(remote.path().join("dir (1)/empty").is_dir());
    }
}

#[test]
fn scp_uses_separate_arguments_and_literal_remote_globs() {
    let client = SftpClient::new(&Endpoint::Sftp {
        host: "::1".into(),
        port: Some(2222),
    })
    .unwrap()
    .with_method(TransferMethod::Scp);
    let command = client
        .payload(RemoteSftpOperation::Download {
            remote: "./item [1]*?".into(),
            local: "temp".into(),
        })
        .unwrap();
    assert_eq!(command.program(), "scp");
    assert!(command.args().iter().any(|arg| arg == "-B"));
    assert!(command.args().ends_with(&[
        OsString::from("--"),
        r"[::1]:./item \[1\]\*\?".into(),
        "temp".into()
    ]));
    assert!(command.script().is_empty());
}
