//! Single-file binary transfers over a dedicated TCP or serial connection.
//! The receiver chooses the destination. No peer path or command is executed.
mod xy;
mod z;

use super::*;
use std::io::{Read, Write};
use windterm_protocol::{Connection, Endpoint, Event};
use windterm_terminal::TerminalOptions;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modem {
    Xmodem,
    Ymodem,
    Zmodem,
}

const CAN: u8 = 0x18;
const TIMEOUT: Error = Error::Io(io::ErrorKind::TimedOut);
const INVALID: Error = Error::ModemFailed;
const ATTEMPTS: usize = 10;

impl Modem {
    pub fn send(
        self,
        endpoint: Endpoint,
        browser: &LocalFileBrowser,
        path: impl AsRef<Path>,
    ) -> Result<TransferTask, Error> {
        let (path, size) = browser.resolve_upload(path.as_ref())?;
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| listable_name(n))
            .ok_or(Error::InvalidPath)?;
        let mut input = fs::File::open(&path)?;
        let info = format!("{name}\0{size} 0 100644 0 1 {size}\0");
        if info.len() > 1024 || (self == Self::Zmodem && size > u32::MAX as u64) {
            return Err(Error::SizeMismatch);
        }
        start(endpoint, TransferDirection::Upload, size, move |wire| {
            match self {
                Self::Zmodem => z::send(wire, &mut input, size as u32, info.as_bytes())?,
                _ => xy::send(
                    wire,
                    &mut input,
                    size,
                    (self == Self::Ymodem).then_some(info.as_bytes()),
                )?,
            }
            wire.control.finalize()
        })
    }

    /// XMODEM does not encode file length. Supply it to discard only padding,
    /// or use None to preserve every byte of the final block.
    pub fn receive(
        self,
        endpoint: Endpoint,
        browser: &LocalFileBrowser,
        path: impl AsRef<Path>,
        expected: Option<u64>,
    ) -> Result<TransferTask, Error> {
        let dest = browser.resolve_new(path)?;
        if dest.try_exists()? {
            return Err(Error::AlreadyExists);
        }
        let mut temp = tempfile::Builder::new()
            .prefix(".windterm-")
            .suffix(".part")
            .tempfile_in(dest.parent().ok_or(Error::InvalidPath)?)?;
        start(
            endpoint,
            TransferDirection::Download,
            expected.unwrap_or(0),
            move |wire| {
                match self {
                    Self::Zmodem => z::receive(wire, &mut temp, expected)?,
                    _ => xy::receive(wire, &mut temp, self == Self::Ymodem, expected)?,
                }
                temp.flush()?;
                wire.control.finalize()?;
                temp.persist_noclobber(dest)
                    .map_err(|e| match e.error.kind() {
                        io::ErrorKind::AlreadyExists => Error::AlreadyExists,
                        _ => e.error.into(),
                    })?;
                Ok(())
            },
        )
    }
}

fn start(
    endpoint: Endpoint,
    direction: TransferDirection,
    size: u64,
    work: impl FnOnce(&mut Wire<'_>) -> Result<(), Error> + Send + 'static,
) -> Result<TransferTask, Error> {
    if !matches!(endpoint, Endpoint::Serial { .. } | Endpoint::Tcp { .. })
        || endpoint.validate().is_err()
    {
        return Err(Error::UnsupportedEndpoint);
    }
    TransferTask::spawn(direction, size, move |control| {
        control.check()?;
        let channel =
            Connection::open(&endpoint, TerminalOptions::default()).map_err(|_| INVALID)?;
        let mut wire = Wire {
            channel,
            control,
            bytes: Vec::new().into_iter(),
        };
        let result = work(&mut wire);
        if result.is_err() {
            let _ = wire.channel.send(&[CAN; 8]);
        }
        result
    })
}

struct Wire<'a> {
    channel: Connection,
    control: &'a Control,
    bytes: std::vec::IntoIter<u8>,
}

impl Wire<'_> {
    fn send(&mut self, bytes: &[u8]) -> Result<(), Error> {
        self.control.check()?;
        self.channel.send(bytes).map_err(|_| INVALID)
    }

    fn byte(&mut self) -> Result<u8, Error> {
        let mut start = None;
        loop {
            if let Some(b) = self.bytes.next() {
                return Ok(b);
            }
            self.control.check()?;
            if start.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(5) {
                return Err(TIMEOUT);
            }
            match self.channel.poll(Duration::from_millis(50)) {
                Ok(Event::Data(bytes)) => self.bytes = bytes.into_iter(),
                Ok(Event::Pending) => {}
                _ => return Err(INVALID),
            }
        }
    }

    fn progress(&self, size: u64) {
        self.control.bytes.store(size, Ordering::Relaxed);
    }

    fn length(&self, info: &[u8], expected: Option<u64>) -> Result<u64, Error> {
        let mut fields = info.split(|&b| b == 0);
        if fields.next().is_none_or(<[u8]>::is_empty) {
            return Err(INVALID);
        }
        let size: u64 = std::str::from_utf8(fields.next().ok_or(INVALID)?)
            .ok()
            .and_then(|s| s.split_ascii_whitespace().next()?.parse().ok())
            .ok_or(INVALID)?;
        if expected.is_some_and(|n| n != size) {
            return Err(Error::SizeMismatch);
        }
        self.control.total.store(size, Ordering::Relaxed);
        Ok(size)
    }
}

fn crc16(data: &[u8]) -> u16 {
    let mut crc = 0u16;
    for &b in data {
        crc ^= u16::from(b) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}
