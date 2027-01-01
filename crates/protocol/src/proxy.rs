//! Bounded HTTP CONNECT and SOCKS5 negotiation. Read exactly the proxy
//! handshake so a coalesced first terminal packet stays on the socket.
use crate::{Error, connect, endpoint::valid_host};
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    net::{IpAddr, TcpStream},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProxyKind {
    Http,
    Socks5,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proxy {
    pub kind: ProxyKind,
    pub host: String,
    pub port: u16,
}

impl Proxy {
    pub(crate) fn valid(&self) -> bool {
        valid_host(&self.host) && self.port != 0
    }

    pub(crate) fn open(&self, host: &str, port: u16) -> Result<TcpStream, Error> {
        let mut stream = connect(&self.host, self.port)?;
        let start = Instant::now();
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        match self.kind {
            ProxyKind::Http => {
                let authority = if host.contains(':') {
                    format!("[{host}]:{port}")
                } else {
                    format!("{host}:{port}")
                };
                write!(
                    stream,
                    "CONNECT {authority} HTTP/1.1\r\nHost: {authority}\r\n\r\n"
                )?;
                let mut bytes = Vec::new();
                while !bytes.ends_with(b"\r\n\r\n") {
                    if bytes.len() >= 16384 || start.elapsed() >= Duration::from_secs(10) {
                        return Err(Error::Open);
                    }
                    let mut byte = [0];
                    stream.read_exact(&mut byte)?;
                    bytes.push(byte[0]);
                }
                let mut fields = bytes.split(|b| *b == b' ');
                if !matches!(fields.next(), Some(b"HTTP/1.0" | b"HTTP/1.1"))
                    || !fields.next().is_some_and(|s| {
                        s.starts_with(b"200") && (s.len() == 3 || s.get(3) == Some(&b'\r'))
                    })
                {
                    return Err(Error::Open);
                }
            }
            ProxyKind::Socks5 => {
                stream.write_all(&[5, 1, 0])?;
                let mut choice = [0; 2];
                stream.read_exact(&mut choice)?;
                if choice != [5, 0] {
                    return Err(Error::Open);
                }
                let mut request = vec![5, 1, 0];
                match host.parse::<IpAddr>() {
                    Ok(IpAddr::V4(ip)) => {
                        request.push(1);
                        request.extend(ip.octets());
                    }
                    Ok(IpAddr::V6(ip)) => {
                        request.push(4);
                        request.extend(ip.octets());
                    }
                    Err(_) => {
                        request.extend([3, host.len() as u8]);
                        request.extend(host.as_bytes());
                    }
                }
                request.extend(port.to_be_bytes());
                stream.write_all(&request)?;
                let mut head = [0; 4];
                stream.read_exact(&mut head)?;
                if head[..3] != [5, 0, 0] {
                    return Err(Error::Open);
                }
                let len = match head[3] {
                    1 => 4,
                    4 => 16,
                    3 => {
                        let mut len = [0];
                        stream.read_exact(&mut len)?;
                        usize::from(len[0])
                    }
                    _ => return Err(Error::Open),
                };
                stream.read_exact(&mut [0u8; 257][..len + 2])?;
            }
        }
        stream.set_read_timeout(None)?;
        Ok(stream)
    }
}
