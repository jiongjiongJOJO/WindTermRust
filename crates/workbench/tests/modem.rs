use std::{
    fs,
    io::{self, Read, Write},
    net::{Shutdown, TcpListener, TcpStream},
    thread,
    time::Duration,
};
use windterm_protocol::Endpoint;
use windterm_workbench::{
    FileBrowserError, LocalFileBrowser,
    Modem::{Xmodem, Ymodem, Zmodem},
    TransferState,
};

fn listener() -> (TcpListener, Endpoint) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    (
        listener,
        Endpoint::Tcp {
            host: "127.0.0.1".into(),
            port,
        },
    )
}

fn relay(mut a: TcpStream, mut b: TcpStream) {
    let _ = io::copy(&mut a, &mut b);
    let _ = b.shutdown(Shutdown::Write);
}

#[test]
fn round_trips_binary_and_empty_files_across_independent_channels() {
    for modem in [Xmodem, Ymodem, Zmodem] {
        for n in [0, 32769] {
            let data: Vec<u8> = (0..=255).cycle().take(n).collect();
            let dir = tempfile::tempdir().unwrap();
            let browser = LocalFileBrowser::new(dir.path()).unwrap();
            browser.create_file("data", &data).unwrap();
            let (tx, out) = listener();
            let (rx, input) = listener();
            let mut send = modem.send(out, &browser, "data").unwrap();
            let mut receive = modem
                .receive(input, &browser, "out", Some(n as u64))
                .unwrap();
            let a = tx.accept().unwrap().0;
            let b = rx.accept().unwrap().0;
            a.set_nodelay(true).unwrap();
            b.set_nodelay(true).unwrap();
            let (aa, bb) = (a.try_clone().unwrap(), b.try_clone().unwrap());
            let forward = thread::spawn(move || relay(a, b));
            let back = thread::spawn(move || relay(bb, aa));
            let (s, r) = (send.wait(), receive.wait());
            assert_eq!(
                (s.state, r.state),
                (TransferState::Succeeded, TransferState::Succeeded),
                "{modem:?} {n}"
            );
            assert_eq!(
                (s.transferred, r.total, r.transferred),
                (n as u64, n as u64, n as u64)
            );
            assert!(fs::read(dir.path().join("out")).unwrap() == data);
            forward.join().unwrap();
            back.join().unwrap();
        }
    }
}

#[test]
fn disconnect_cancel_and_corrupt_blocks_leave_no_destination() {
    for modem in [Xmodem, Ymodem, Zmodem] {
        let dir = tempfile::tempdir().unwrap();
        let browser = LocalFileBrowser::new(dir.path()).unwrap();
        for cancel in [false, true] {
            let (rx, endpoint) = listener();
            let mut task = modem.receive(endpoint, &browser, "out", None).unwrap();
            let mut peer = rx.accept().unwrap().0;
            let mut signal = [0];
            peer.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            peer.read_exact(&mut signal).unwrap();
            if modem == Xmodem {
                let mut bad = [1; 133];
                bad[2] = 254;
                peer.write_all(&bad).unwrap();
                peer.read_exact(&mut signal).unwrap();
                assert_eq!(signal, [21]);
            }
            if cancel {
                task.cancel();
                assert_eq!(task.wait().state, TransferState::Cancelled);
            } else {
                drop(peer);
                assert!(matches!(task.wait().state, TransferState::Failed(_)));
            }
            assert!(browser.list().unwrap().is_empty());
        }
        browser.create_file("out", b"keep").unwrap();
        assert!(matches!(
            modem.receive(listener().1, &browser, "out", None),
            Err(FileBrowserError::AlreadyExists)
        ));
    }
}

#[cfg(unix)]
fn external(modem: windterm_workbench::Modem, program: &str, transmit: bool) {
    use std::{
        os::fd::OwnedFd,
        process::{Command, Stdio},
    };
    let Some(bin) = std::env::var_os("WINDTERM_TEST_LRZSZ") else {
        return;
    };
    let data: Vec<u8> = (0..=255).cycle().take(4096).collect();
    let dir = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let browser = LocalFileBrowser::new(dir.path()).unwrap();
    let (listener, endpoint) = listener();
    let mut cmd = Command::new(std::path::PathBuf::from(bin).join(program));
    cmd.current_dir(other.path()).args(["-q", "-b"]);
    let mut task = if transmit {
        browser.create_file("data", &data).unwrap();
        if modem == Xmodem {
            cmd.args(["-c", "data"]);
        }
        modem.send(endpoint, &browser, "data").unwrap()
    } else {
        fs::write(other.path().join("data"), &data).unwrap();
        cmd.arg("data");
        modem
            .receive(endpoint, &browser, "data", Some(data.len() as u64))
            .unwrap()
    };
    let peer = listener.accept().unwrap().0;
    let mut child = cmd
        .stdin(Stdio::from(OwnedFd::from(peer.try_clone().unwrap())))
        .stdout(Stdio::from(OwnedFd::from(peer)))
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    drop(cmd);
    let state = task.wait().state;
    if state != TransferState::Succeeded {
        let _ = child.kill();
    }
    let status = child.wait().unwrap();
    assert_eq!(state, TransferState::Succeeded, "{program}");
    assert!(status.success(), "{program}");
    let dest = if transmit { other } else { dir };
    assert!(fs::read(dest.path().join("data")).unwrap() == data);
}

#[test]
#[cfg(unix)]
fn lrzsz_sender() {
    for (modem, peer) in [(Xmodem, "sx"), (Ymodem, "sb"), (Zmodem, "sz")] {
        external(modem, peer, false);
    }
}

#[test]
#[cfg(unix)]
fn lrzsz_receiver() {
    for (modem, peer) in [(Xmodem, "rx"), (Ymodem, "rb"), (Zmodem, "rz")] {
        external(modem, peer, true);
    }
}
