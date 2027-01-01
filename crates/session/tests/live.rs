use std::{
    io::{Read, Write},
    net::TcpListener,
    time::{Duration, Instant},
};
use windterm_protocol::{Endpoint, Error};
use windterm_session::{Protocol, SessionError, SessionEvent, SessionManager, SessionState};

fn endpoint(listener: &TcpListener) -> Endpoint {
    Endpoint::Tcp {
        host: "127.0.0.1".into(),
        port: listener.local_addr().unwrap().port(),
    }
}

#[test]
fn live_session_drains_to_its_own_screen_stops_and_reconnects() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let mut sessions = SessionManager::default();
    let id = sessions.create("stream", Protocol::Tcp).unwrap();
    let target = endpoint(&listener);
    sessions.connect(id, &target).unwrap();
    assert!(sessions.get(id).unwrap().is_connected());
    assert_eq!(
        sessions.connect(id, &target),
        Err(SessionError::AlreadyRunning)
    );
    let mut peer = listener.accept().unwrap().0;
    peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let copy = sessions.duplicate(id, "copy").unwrap();
    assert!(!sessions.get(copy).unwrap().is_connected());
    let previous = sessions.get(id).unwrap().options();
    assert_eq!(sessions.resize(id, 0, 10), Err(SessionError::InvalidSize));
    assert_eq!(sessions.get(id).unwrap().options(), previous);
    sessions.resize(id, 100, 30).unwrap();
    sessions.send(id, b"hello").unwrap();
    let mut buffer = [0; 5];
    peer.read_exact(&mut buffer).unwrap();
    assert_eq!(&buffer, b"hello");
    peer.write_all(b"\x1b[3;2H\xe7").unwrap();
    peer.write_all(b"\x95\x8c\x1b[31").unwrap();
    drop(peer);
    let start = Instant::now();
    loop {
        assert!(start.elapsed() < Duration::from_secs(5));
        if sessions.poll(id, Duration::from_millis(50)).unwrap() == SessionEvent::Closed(None) {
            break;
        }
    }
    assert_eq!(sessions.get(id).unwrap().state(), SessionState::Stopped);
    assert_eq!(
        sessions
            .get(id)
            .unwrap()
            .terminal()
            .unwrap()
            .screen()
            .rows()[2]
            .text(),
        " 界"
    );
    assert_eq!(sessions.send(id, b"x"), Err(SessionError::NotRunning));
    let wrong = Endpoint::shell();
    assert_eq!(
        sessions.connect(id, &wrong),
        Err(SessionError::Channel(Error::InvalidEndpoint))
    );
    assert_eq!(
        sessions
            .get(id)
            .unwrap()
            .terminal()
            .unwrap()
            .screen()
            .rows()[2]
            .text(),
        " 界"
    );
    sessions.connect(id, &target).unwrap();
    let mut peer = listener.accept().unwrap().0;
    peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    peer.write_all(b"m").unwrap();
    assert_eq!(
        sessions.poll(id, Duration::from_secs(5)).unwrap(),
        SessionEvent::Output(1)
    );
    let screen = sessions.get(id).unwrap().terminal().unwrap().screen();
    assert_eq!(screen.rows()[0].text(), "m");
    assert_eq!(screen.columns(), 100);
    assert!(screen.rows()[2].text().is_empty());
    sessions.close(id).unwrap();
    assert_eq!(peer.read(&mut [0]).unwrap(), 0);
    assert_eq!(sessions.selected(), Some(copy));
}

#[test]
fn offline_and_failed_connections_leave_state_consistent() {
    let mut sessions = SessionManager::default();
    let id = sessions.create("local", Protocol::Shell).unwrap();
    sessions.start(id).unwrap();
    assert_eq!(
        sessions.poll(id, Duration::ZERO),
        Err(SessionError::NotConnected)
    );
    assert_eq!(sessions.send(id, b"x"), Err(SessionError::NotConnected));
    sessions.feed(id, b"kept").unwrap();
    sessions.stop(id).unwrap();
    let target = Endpoint::Shell {
        program: Some("/missing-example/windterm-missing".into()),
        args: vec![],
    };
    let e = sessions.connect(id, &target).unwrap_err();
    assert!(!format!("{e:?} {e}").contains("example"));
    assert_eq!(sessions.get(id).unwrap().state(), SessionState::Stopped);
    assert_eq!(
        sessions
            .get(id)
            .unwrap()
            .terminal()
            .unwrap()
            .screen()
            .rows()[0]
            .text(),
        "kept"
    );
}

#[cfg(any(windows, unix))]
#[test]
fn interactive_shell_resize_calculation_and_exit_leave_final_screen() {
    #[cfg(windows)]
    let (program, args, input) = (
        "cmd.exe",
        vec!["/d".into(), "/q".into()],
        "set /a 123*7\recho DONE\rexit 7\r",
    );
    #[cfg(unix)]
    let (program, args, input) = ("/bin/sh", vec![], "echo $((123*7)); echo DONE; exit 7\r");
    let mut manager = SessionManager::default();
    let id = manager.create("shell", Protocol::Shell).unwrap();
    manager
        .connect(
            id,
            &Endpoint::Shell {
                program: Some(program.into()),
                args,
            },
        )
        .unwrap();
    manager.resize(id, 112, 32).unwrap();
    manager.send(id, input.as_bytes()).unwrap();
    let start = Instant::now();
    loop {
        assert!(start.elapsed() < Duration::from_secs(2));
        if let SessionEvent::Closed(code) = manager.poll(id, Duration::from_millis(25)).unwrap() {
            assert_eq!(code, Some(7));
            break;
        }
    }
    let s = manager.get(id).unwrap();
    assert_eq!(s.state(), SessionState::Stopped);
    let rows = s.terminal().unwrap().screen().rows();
    assert!(rows.iter().any(|r| r.text().contains("861")));
    assert!(rows.iter().any(|r| r.text().contains("DONE")));
    assert_eq!(
        manager.poll(id, Duration::ZERO),
        Err(SessionError::NotRunning)
    );
}
