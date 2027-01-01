use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    time::{Duration, Instant},
};

use windterm_protocol::{Connection, Endpoint, Error, Event};
use windterm_terminal::TerminalOptions;

const LIMIT: Duration = Duration::from_secs(5);

fn receive(connection: &mut Connection, count: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    let start = Instant::now();
    while bytes.len() < count {
        assert!(start.elapsed() < LIMIT, "read deadline");
        match connection.poll(Duration::from_millis(50)).unwrap() {
            Event::Pending => (),
            Event::Data(chunk) => bytes.extend(chunk),
            Event::Closed(_) => panic!("early EOF"),
        }
    }
    bytes
}

fn until_closed(connection: &mut Connection) -> (Vec<u8>, Option<u32>) {
    drain_until_closed(connection, |_, _| {})
}

fn drain_until_closed(
    connection: &mut Connection,
    mut on_data: impl FnMut(&mut Connection, &[u8]),
) -> (Vec<u8>, Option<u32>) {
    let mut bytes = Vec::new();
    let start = Instant::now();
    loop {
        assert!(start.elapsed() < LIMIT, "exit deadline");
        match connection.poll(Duration::from_millis(50)).unwrap() {
            Event::Pending => (),
            Event::Data(chunk) => {
                on_data(connection, &chunk);
                bytes.extend(chunk);
            }
            Event::Closed(code) => return (bytes, code),
        }
    }
}

fn loopback(telnet: bool) -> (Connection, TcpStream) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let host = "127.0.0.1".to_owned();
    let port = listener.local_addr().unwrap().port();
    let endpoint = if telnet {
        Endpoint::Telnet { host, port }
    } else {
        Endpoint::Tcp { host, port }
    };
    let connection = Connection::open(&endpoint, TerminalOptions::default()).unwrap();
    let peer = listener.accept().unwrap().0;
    peer.set_read_timeout(Some(LIMIT)).unwrap();
    (connection, peer)
}

#[test]
fn tcp_is_binary_clean_and_drains_before_eof() {
    let (mut connection, mut peer) = loopback(false);
    assert!(matches!(
        connection.poll(Duration::ZERO),
        Ok(Event::Pending)
    ));
    let all: Vec<_> = (0..=255).collect();
    connection.send(&all).unwrap();
    let mut buf = [0; 256];
    peer.read_exact(&mut buf).unwrap();
    assert_eq!(buf.as_slice(), all);
    peer.write_all(&all).unwrap();
    drop(peer);
    assert_eq!(until_closed(&mut connection), (all, None));
    assert_eq!(connection.send(b"x"), Err(Error::Closed));
}

#[test]
fn dropping_an_idle_tcp_connection_releases_the_peer() {
    let (connection, mut peer) = loopback(false);
    drop(connection);
    assert_eq!(peer.read(&mut [0]).unwrap(), 0);
}

#[test]
fn telnet_negotiates_before_display_and_reports_resizes() {
    let (mut connection, mut peer) = loopback(true);
    peer.write_all(&[255, 253]).unwrap();
    assert!(matches!(connection.poll(LIMIT), Ok(Event::Pending)));
    peer.write_all(&[31, 255, 251, 3, b'X', 255, 255]).unwrap();
    assert_eq!(receive(&mut connection, 2), [b'X', 255]);
    connection
        .resize(TerminalOptions::new(120, 50, 0).unwrap())
        .unwrap();
    connection.send(b"a\n\xff").unwrap();
    let expected = [
        255, 251, 31, 255, 250, 31, 0, 80, 0, 24, 255, 240, 255, 253, 3, 255, 250, 31, 0, 120, 0,
        50, 255, 240, b'a', 13, 10, 255, 255,
    ];
    let mut buf = [0; 29];
    peer.read_exact(&mut buf).unwrap();
    assert_eq!(buf, expected);
}

#[test]
fn invalid_endpoints_are_rejected_before_io_without_echo() {
    for host in [
        "", "-bad", "a b", "a/b", "a:b", "a\nb", "a;echo", "a..b", "a$()",
    ] {
        for endpoint in [
            Endpoint::Ssh {
                host: host.into(),
                port: None,
            },
            Endpoint::Sftp {
                host: host.into(),
                port: None,
            },
        ] {
            assert!(matches!(
                Connection::open(&endpoint, TerminalOptions::default()),
                Err(Error::InvalidEndpoint)
            ));
        }
    }
    for host in ["lab", "dev_1", "127.0.0.1", "::1", "test.example."] {
        assert!(
            Endpoint::Ssh {
                host: host.into(),
                port: None
            }
            .validate()
            .is_ok()
        );
    }
    for endpoint in [
        Endpoint::Telnet {
            host: "localhost".into(),
            port: 0,
        },
        Endpoint::Tcp {
            host: "localhost".into(),
            port: 0,
        },
        Endpoint::Serial {
            device: "test".into(),
            baud_rate: 0,
        },
    ] {
        assert_eq!(endpoint.validate(), Err(Error::InvalidEndpoint));
    }
}

#[cfg(unix)]
#[test]
fn shell_has_a_real_tty_receives_input_resizes_and_exits() {
    let endpoint = Endpoint::Shell {
        program: Some("/bin/sh".into()),
        args: vec!["-c".into(), "test -t 0 && test -t 1 || exit 1; stty -echo; stty size; read -r line; printf '<%s>\\n' \"$line\"; stty size; exit 7".into()],
    };
    let mut connection = Connection::open(&endpoint, TerminalOptions::default()).unwrap();
    assert_eq!(receive(&mut connection, 7), b"24 80\r\n");
    connection
        .resize(TerminalOptions::new(132, 42, 0).unwrap())
        .unwrap();
    connection.send("你好\r".as_bytes()).unwrap();
    let (data, code) = until_closed(&mut connection);
    assert_eq!(data, "<你好>\r\n42 132\r\n".as_bytes());
    assert_eq!(code, Some(7));
}

#[cfg(unix)]
#[test]
fn serial_round_trip_on_a_virtual_port_survives_idle_timeouts() {
    use serialport::{SerialPort, TTYPort};
    let (mut peer, slave) = TTYPort::pair().unwrap();
    peer.set_timeout(LIMIT).unwrap();
    let device = slave.name().unwrap();
    drop(slave);
    let target = Endpoint::Serial {
        device,
        baud_rate: 115200,
    };
    let mut channel = Connection::open(&target, TerminalOptions::default()).unwrap();
    assert!(matches!(
        channel.poll(Duration::from_millis(220)),
        Ok(Event::Pending)
    ));
    channel.send(b"\x00\xff\r\n").unwrap();
    let mut out = [0; 4];
    peer.read_exact(&mut out).unwrap();
    assert_eq!(out, *b"\x00\xff\r\n");
    peer.write_all(b"\x1b[2J").unwrap();
    assert_eq!(receive(&mut channel, 4), b"\x1b[2J");
    drop(channel);
    let mut reopened = Connection::open(&target, TerminalOptions::default()).unwrap();
    peer.write_all(b"next").unwrap();
    assert_eq!(receive(&mut reopened, 4), b"next");
}

#[cfg(unix)]
#[test]
fn pty_write_larger_than_the_read_queue_does_not_deadlock() {
    let endpoint = Endpoint::Shell {
        program: Some("/bin/sh".into()),
        args: vec!["-c".into(), "stty raw -echo; printf '!'; exec cat".into()],
    };
    let mut terminal = Connection::open(&endpoint, TerminalOptions::default()).unwrap();
    assert_eq!(receive(&mut terminal, 1), b"!");
    let payload = b"12345678".repeat(65536);
    terminal.send(&payload).unwrap();
    assert!(receive(&mut terminal, payload.len()) == payload);
}

#[test]
fn dropping_a_channel_with_a_full_queue_does_not_wait_for_the_peer() {
    let (connection, mut peer) = loopback(false);
    peer.set_write_timeout(Some(LIMIT)).unwrap();
    let producer = std::thread::spawn(move || {
        let _ = peer.write_all(&vec![1; 1024 * 1024]);
    });
    std::thread::sleep(Duration::from_millis(50));
    drop(connection);
    producer.join().unwrap();
}

#[test]
fn repeatedly_cancel_idle_and_full_tcp_readers() {
    let start = Instant::now();
    for i in 0..50 {
        let (channel, mut peer) = loopback(false);
        if i % 2 == 0 {
            peer.write_all(&[42; 16384]).unwrap();
        }
        drop(channel);
        assert_eq!(peer.read(&mut [0]).unwrap_or(0), 0);
    }
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[cfg(any(windows, unix))]
#[test]
fn child_status_follows_the_last_byte_even_on_immediate_exit() {
    for large in [false, true] {
        #[cfg(windows)]
        let endpoint = Endpoint::Shell {
            program: Some("cmd.exe".into()),
            args: vec!["/d".into(), "/c".into(), if large {
                "(for /l %i in (1,1,5000) do @echo 0123456789abcdefghijklmnopqrstuvwxyz) & echo FINAL-MARK & exit /b 7"
            } else { "echo FINAL-MARK & exit /b 7" }.into()],
        };
        #[cfg(unix)]
        let endpoint = Endpoint::Shell {
            program: Some("/bin/sh".into()),
            args: vec!["-c".into(), if large {
                "i=0; while [ $i -lt 5000 ]; do echo 0123456789abcdefghijklmnopqrstuvwxyz; i=$((i+1)); done; echo FINAL-MARK; exit 7"
            } else { "echo FINAL-MARK; exit 7" }.into()],
        };
        let options = TerminalOptions::default();
        let mut connection = Connection::open(&endpoint, options).unwrap();
        let mut terminal = windterm_terminal::Terminal::new(options);
        let start = Instant::now();
        // ConPTY can query the initial cursor position before starting the child.
        // Reply through the real parser, even when a query spans multiple reads.
        let (data, code) = drain_until_closed(&mut connection, |connection, chunk| {
            terminal.feed(chunk);
            let reply = terminal.take_replies();
            if !reply.is_empty() {
                connection.send(&reply).unwrap();
            }
        });
        assert_eq!(code, Some(7));
        assert!(data.windows(10).any(|s| s == b"FINAL-MARK"));
        if large {
            assert!(data.len() > 128 * 1024);
        } else {
            assert!(start.elapsed() < Duration::from_secs(2));
        }
        assert!(matches!(
            connection.poll(Duration::ZERO),
            Err(Error::Closed)
        ));
    }
}

#[cfg(unix)]
#[test]
fn fifty_short_pty_runs_each_drain_and_reap() {
    for _ in 0..50 {
        let mut channel = Connection::open(
            &Endpoint::Shell {
                program: Some("/bin/sh".into()),
                args: vec!["-c".into(), "printf done; exit 7".into()],
            },
            TerminalOptions::default(),
        )
        .unwrap();
        assert_eq!(until_closed(&mut channel), (b"done".to_vec(), Some(7)));
    }
}
