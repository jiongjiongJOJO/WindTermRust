use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
    time::Duration,
};
use windterm_protocol::{Connection, Endpoint, Event, Proxy, ProxyKind};
use windterm_terminal::TerminalOptions;

#[test]
fn proxy_negotiation_preserves_the_first_payload_and_rejects_truncated_replies() {
    for kind in [ProxyKind::Http, ProxyKind::Socks5] {
        for fail in [false, true] {
            let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let port = listener.local_addr().unwrap().port();
            let peer = thread::spawn(move || {
                let (mut socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                match kind {
                    ProxyKind::Http => {
                        let mut bytes = Vec::new();
                        while !bytes.ends_with(b"\r\n\r\n") {
                            let mut b = [0];
                            socket.read_exact(&mut b).unwrap();
                            bytes.push(b[0]);
                        }
                        assert!(bytes.starts_with(b"CONNECT test.invalid:4321 HTTP/1.1\r\n"));
                        if fail {
                            socket.write_all(b"HTTP/1.1 502").unwrap();
                            return;
                        }
                        socket.write_all(b"HTTP/1.1 200 OK\r\n\r\nfirst").unwrap();
                    }
                    ProxyKind::Socks5 => {
                        let mut hello = [0; 3];
                        socket.read_exact(&mut hello).unwrap();
                        assert_eq!(hello, [5, 1, 0]);
                        socket.write_all(&[5, 0]).unwrap();
                        let mut bytes = [0; 19];
                        socket.read_exact(&mut bytes).unwrap();
                        assert_eq!(&bytes[..5], &[5, 1, 0, 3, 12]);
                        assert_eq!(&bytes[17..], &4321u16.to_be_bytes());
                        if fail {
                            socket.write_all(&[5, 0, 0, 1, 0]).unwrap();
                            return;
                        }
                        socket
                            .write_all(b"\x05\0\0\x01\x7f\0\0\x01\0\0first")
                            .unwrap();
                    }
                }
                let mut reply = [0; 2];
                socket.read_exact(&mut reply).unwrap();
                assert_eq!(&reply, b"ok");
            });
            let endpoint = Endpoint::Proxied {
                host: "test.invalid".into(),
                port: 4321,
                telnet: false,
                proxy: Proxy {
                    kind,
                    host: "127.0.0.1".into(),
                    port,
                },
            };
            let result = Connection::open(&endpoint, TerminalOptions::default());
            if fail {
                assert!(result.is_err());
            } else {
                let mut channel = result.unwrap();
                let mut data = Vec::new();
                while data.len() < 5 {
                    let Event::Data(chunk) = channel.poll(Duration::from_secs(2)).unwrap() else {
                        panic!("missing data")
                    };
                    data.extend(chunk);
                }
                assert_eq!(&data, b"first");
                channel.send(b"ok").unwrap();
            }
            peer.join().unwrap();
        }
    }
}

#[cfg(unix)]
#[test]
fn custom_process_gets_the_configured_terminal_name() {
    use windterm_terminal::TerminalType;
    let endpoint = Endpoint::Custom {
        program: "/bin/sh".into(),
        args: vec!["-c".into(), "printf %s \"$TERM\"".into()],
    };
    let mut c = Connection::open(
        &endpoint,
        TerminalOptions::default().with_type(TerminalType::new("vt420").unwrap()),
    )
    .unwrap();
    let mut bytes = Vec::new();
    while let Event::Data(chunk) = c.poll(Duration::from_secs(3)).unwrap() {
        bytes.extend(chunk);
    }
    assert_eq!(&bytes, b"vt420");
}
