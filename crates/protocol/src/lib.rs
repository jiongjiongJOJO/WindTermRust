//! Explicit, bidirectional terminal connections. Bounded queues keep terminal
//! rendering independent from blocking reads and PTY writes.

mod endpoint;
mod proxy;
mod pty;
mod ssh;
mod telnet;

use std::{
    fmt,
    io::{self, Read, Write},
    net::{Shutdown, TcpStream, ToSocketAddrs},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError},
    },
    thread,
    time::{Duration, Instant},
};

pub use endpoint::{Endpoint, Protocol};
pub use proxy::{Proxy, ProxyKind};
use pty::Process;
use serialport::SerialPort;
pub use ssh::{PortForward, SshOptions};
use telnet::Telnet;
use windterm_terminal::TerminalOptions;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidEndpoint,
    Open,
    Io(io::ErrorKind),
    Resize,
    Busy,
    Closed,
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error.kind())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidEndpoint => f.write_str("invalid connection settings"),
            Self::Open => f.write_str("cannot open terminal channel"),
            Self::Io(kind) => write!(f, "channel I/O error ({kind})"),
            Self::Resize => f.write_str("cannot resize terminal channel"),
            Self::Busy => f.write_str("terminal input queue full"),
            Self::Closed => f.write_str("channel closed"),
        }
    }
}

impl std::error::Error for Error {}

#[derive(PartialEq, Eq)]
pub enum Event {
    Pending,
    Data(Vec<u8>),
    /// A process reports its exit code. Streams report EOF without a code.
    Closed(Option<u32>),
}

type Reader = Box<dyn Read + Send>;
type Incoming = Result<Vec<u8>, Error>;

enum Channel {
    Network(TcpStream),
    Serial(Box<dyn SerialPort>),
    Process(Process),
}

pub struct Connection {
    channel: Channel,
    incoming: Receiver<Incoming>,
    cancelled: Arc<AtomicBool>,
    reader: Option<thread::JoinHandle<()>>,
    telnet: Option<Box<Telnet>>,
    eof: bool,
    finished: bool,
}

fn connect(host: &str, port: u16) -> Result<TcpStream, Error> {
    let addresses = (host, port).to_socket_addrs()?;
    let start = Instant::now();
    let mut last = Error::Open;
    for address in addresses {
        let left = Duration::from_secs(10).saturating_sub(start.elapsed());
        if left.is_zero() {
            return Err(Error::Io(io::ErrorKind::TimedOut));
        }
        match TcpStream::connect_timeout(&address, left) {
            Ok(stream) => {
                stream.set_nodelay(true)?;
                stream.set_write_timeout(Some(Duration::from_secs(5)))?;
                return Ok(stream);
            }
            Err(error) => last = error.into(),
        }
    }
    Err(last)
}

impl Connection {
    pub fn open(endpoint: &Endpoint, size: TerminalOptions) -> Result<Self, Error> {
        Self::open_notifying(endpoint, size, None)
    }

    /// Optionally unpark a consumer after each read, including EOF.
    pub fn open_notifying(
        endpoint: &Endpoint,
        size: TerminalOptions,
        wake: Option<thread::Thread>,
    ) -> Result<Self, Error> {
        endpoint.validate()?;
        let (tx, incoming) = mpsc::sync_channel(16);
        let (channel, reader): (Channel, Reader) = match endpoint {
            Endpoint::Tcp { host, port }
            | Endpoint::Telnet { host, port }
            | Endpoint::Proxied { host, port, .. } => {
                let stream = if let Endpoint::Proxied { proxy, .. } = endpoint {
                    proxy.open(host, *port)?
                } else {
                    connect(host, *port)?
                };
                // Windows shutdown may race with a blocking read. Bound that
                // read independently of peer traffic and the write timeout.
                #[cfg(windows)]
                stream.set_read_timeout(Some(Duration::from_millis(200)))?;
                let reader = stream.try_clone()?;
                (Channel::Network(stream), Box::new(reader))
            }
            Endpoint::Serial { device, baud_rate } => {
                let port = serialport::new(device, *baud_rate)
                    .timeout(Duration::from_millis(100))
                    .open()
                    .map_err(|_| Error::Open)?;
                let reader = port.try_clone().map_err(|_| Error::Open)?;
                (Channel::Serial(port), Box::new(reader))
            }
            Endpoint::Tmux { .. }
            | Endpoint::Custom { .. }
            | Endpoint::SshConfigured { .. }
            | Endpoint::Shell { .. }
            | Endpoint::Ssh { .. }
            | Endpoint::Sftp { .. } => {
                let (process, reader) = Process::spawn(endpoint, size, tx.clone())?;
                (Channel::Process(process), reader)
            }
        };
        let cancelled = Arc::new(AtomicBool::new(false));
        let task = start_reader(
            reader,
            tx,
            cancelled.clone(),
            matches!(channel, Channel::Serial(_))
                || (cfg!(windows) && matches!(channel, Channel::Network(_))),
            matches!(channel, Channel::Process(_)),
            wake,
        )?;
        // Serial clones must release the device before reopen. TCP shutdown
        // wakes a blocking read. PTY reads instead end when the slave closes.
        let reader = (!matches!(channel, Channel::Process(_))).then_some(task);
        Ok(Self {
            channel,
            reader,
            incoming,
            cancelled,
            telnet: (endpoint.protocol() == Protocol::Telnet).then(|| Box::new(Telnet::new(size))),
            eof: false,
            finished: false,
        })
    }

    fn write(&mut self, data: &[u8]) -> Result<(), Error> {
        if self.eof {
            return Err(Error::Closed);
        }
        match &mut self.channel {
            Channel::Network(stream) => stream.write_all(data)?,
            Channel::Serial(port) => port.write_all(data)?,
            Channel::Process(process) => process.send(data)?,
        }
        Ok(())
    }

    /// Send one input event. PTY input is queued in order so a large write
    /// cannot block output draining. Busy means no part of the event was
    /// accepted and the caller can retry after polling. Only Telnet escapes data.
    pub fn send(&mut self, bytes: &[u8]) -> Result<(), Error> {
        if let Some(telnet) = &self.telnet {
            self.write(&telnet.encode(bytes))
        } else {
            self.write(bytes)
        }
    }

    pub fn resize(&mut self, size: TerminalOptions) -> Result<(), Error> {
        if self.eof {
            return Err(Error::Closed);
        }
        if let Some(telnet) = &mut self.telnet {
            let mut reply = Vec::new();
            telnet.resize(size, &mut reply);
            self.write(&reply)?;
        } else if let Channel::Process(process) = &self.channel {
            process.resize(size)?;
        }
        Ok(())
    }

    /// Consume at most one queued read. Negotiation without display data
    /// returns Pending. A zero timeout performs a nonblocking poll.
    pub fn poll(&mut self, timeout: Duration) -> Result<Event, Error> {
        if self.finished {
            return Err(Error::Closed);
        }
        let event = self.poll_next(timeout)?;
        self.finished = matches!(event, Event::Closed(_));
        Ok(event)
    }

    fn poll_next(&mut self, timeout: Duration) -> Result<Event, Error> {
        let start = Instant::now();
        if !self.eof {
            let bytes = loop {
                let remaining = timeout.saturating_sub(start.elapsed());
                #[cfg(windows)]
                let remaining = if let Channel::Process(process) = &mut self.channel {
                    process.status(Duration::ZERO)?;
                    remaining.min(Duration::from_millis(25))
                } else {
                    remaining
                };
                match self.incoming.recv_timeout(remaining) {
                    Ok(result) => break result?,
                    Err(RecvTimeoutError::Timeout) if start.elapsed() < timeout => continue,
                    Err(RecvTimeoutError::Timeout) => return Ok(Event::Pending),
                    Err(RecvTimeoutError::Disconnected) => return Err(Error::Closed),
                }
            };
            if !bytes.is_empty() {
                let Some(telnet) = &mut self.telnet else {
                    return Ok(Event::Data(bytes));
                };
                let (mut data, mut reply) = (Vec::with_capacity(bytes.len()), Vec::new());
                telnet.decode(&bytes, &mut data, &mut reply);
                if !reply.is_empty() {
                    self.write(&reply)?;
                }
                return Ok(if data.is_empty() {
                    Event::Pending
                } else {
                    Event::Data(data)
                });
            }
            self.eof = true;
        }
        if let Channel::Process(process) = &mut self.channel {
            let code = process.status(timeout.saturating_sub(start.elapsed()))?;
            Ok(code.map_or(Event::Pending, |value| Event::Closed(Some(value))))
        } else {
            Ok(Event::Closed(None))
        }
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
        if let Channel::Network(socket) = &self.channel {
            let _ = socket.shutdown(Shutdown::Both);
        }
        // Release a full producer before joining a reader or dropping a PTY.
        self.incoming = mpsc::channel().1;
        if let Some(task) = self.reader.take() {
            let _ = task.join();
        }
    }
}

fn start_reader(
    mut reader: Reader,
    tx: mpsc::SyncSender<Incoming>,
    cancelled: Arc<AtomicBool>,
    timed_reads: bool,
    process: bool,
    wake: Option<thread::Thread>,
) -> Result<thread::JoinHandle<()>, Error> {
    let task = thread::Builder::new()
        .name("windterm-read".into())
        .spawn(move || {
            let publish = |event| {
                let sent = tx.send(event);
                if let Some(task) = &wake {
                    task.unpark();
                }
                sent
            };
            let mut buf = [0; 8192];
            while !cancelled.load(Ordering::Acquire) {
                match reader.read(&mut buf) {
                    Ok(n) => {
                        if publish(Ok(buf[..n].to_vec())).is_err() || n == 0 {
                            break;
                        }
                    }
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(e)
                        if timed_reads
                            && matches!(
                                e.kind(),
                                io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                            ) =>
                    {
                        continue;
                    }
                    Err(e) => {
                        let _ = if process && e.kind() == io::ErrorKind::BrokenPipe {
                            publish(Ok(Vec::new()))
                        } else {
                            publish(Err(e.into()))
                        };
                        break;
                    }
                }
            }
        })?;
    Ok(task)
}
