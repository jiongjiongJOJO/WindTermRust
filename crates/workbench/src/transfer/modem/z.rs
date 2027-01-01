//! ZMODEM, CRC-16 negotiation with bounded subpackets and position recovery.
use super::*;
use std::io::{Seek, SeekFrom};

const REQUEST: u8 = 0;
const INIT: u8 = 1;
const ACK: u8 = 3;
const FILE: u8 = 4;
const FIN: u8 = 8;
const POSITION: u8 = 9;
const DATA: u8 = 10;
const EOF: u8 = 11;
const END: u8 = b'h';
const MORE: u8 = b'i';
const QUERY: u8 = b'j';
const WAIT: u8 = b'k';

fn escape(out: &mut Vec<u8>, bytes: &[u8]) {
    for &b in bytes {
        if b & 0x60 == 0 {
            out.extend_from_slice(&[CAN, b ^ 0x40]);
        } else {
            out.push(b);
        }
    }
}

fn send_header(w: &mut Wire<'_>, kind: u8, value: u32) -> Result<(), Error> {
    let mut data = vec![kind];
    data.extend_from_slice(&value.to_le_bytes());
    data.extend_from_slice(&crc16(&data).to_be_bytes());
    let mut out = Vec::with_capacity(24);
    if matches!(kind, FILE | DATA | EOF) {
        out.extend_from_slice(b"*\x18A");
        escape(&mut out, &data);
    } else {
        out.extend_from_slice(b"**\x18B");
        let hex = b"0123456789abcdef";
        for byte in data {
            out.push(hex[(byte >> 4) as usize]);
            out.push(hex[(byte & 15) as usize]);
        }
        out.extend_from_slice(b"\r\x8a");
        if !matches!(kind, FIN | ACK) {
            out.push(0x11);
        }
    }
    w.send(&out)
}

// An escaped terminator cannot be confused with an escaped payload byte.
fn read_byte(w: &mut Wire<'_>) -> Result<Result<u8, u8>, Error> {
    for _ in 0..128 {
        match w.byte()? {
            CAN => {
                return match w.byte()? {
                    CAN => Err(Error::Cancelled),
                    end @ (END | MORE | QUERY | WAIT) => Ok(Err(end)),
                    b'l' => Ok(Ok(0x7f)),
                    b'm' => Ok(Ok(0xff)),
                    ch if ch & 0x60 == 0x40 => Ok(Ok(ch ^ 0x40)),
                    _ => Err(INVALID),
                };
            }
            0x11 | 0x13 | 0x91 | 0x93 => {}
            byte => return Ok(Ok(byte)),
        }
    }
    Err(INVALID)
}

fn binary(w: &mut Wire<'_>) -> Result<u8, Error> {
    read_byte(w)?.map_err(|_| INVALID)
}

fn hex(w: &mut Wire<'_>) -> Result<u8, Error> {
    char::from(w.byte()?)
        .to_digit(16)
        .map(|n| n as u8)
        .ok_or(INVALID)
}

fn header(w: &mut Wire<'_>) -> Result<(u8, u32), Error> {
    let mut padded = false;
    for _ in 0..65536 {
        match w.byte()? {
            b'*' => {
                padded = true;
                continue;
            }
            CAN => {
                let kind = w.byte()?;
                if kind == CAN {
                    return Err(Error::Cancelled);
                }
                if !padded || !matches!(kind, b'A' | b'B') {
                    return Err(INVALID);
                }
                let mut data = [0; 7];
                for b in &mut data {
                    *b = if kind == b'A' {
                        binary(w)?
                    } else {
                        (hex(w)? << 4) | hex(w)?
                    };
                }
                if crc16(&data) != 0 {
                    return Err(INVALID);
                }
                if kind == b'B' {
                    match w.byte()? {
                        b'\r' => {
                            if w.byte()? & 0x7f != b'\n' {
                                return Err(INVALID);
                            }
                        }
                        b'\n' | 0x8a => {}
                        _ => return Err(INVALID),
                    }
                }
                return Ok((data[0], u32::from_le_bytes(data[1..5].try_into().unwrap())));
            }
            _ => padded = false,
        }
    }
    Err(INVALID)
}

fn send_packet(w: &mut Wire<'_>, data: &[u8], end: u8) -> Result<(), Error> {
    let mut out = Vec::with_capacity(data.len() * 2 + 8);
    escape(&mut out, data);
    out.extend_from_slice(&[CAN, end]);
    let mut check = data.to_vec();
    check.push(end);
    escape(&mut out, &crc16(&check).to_be_bytes());
    if end == WAIT {
        out.push(0x11);
    }
    w.send(&out)
}

fn packet(w: &mut Wire<'_>) -> Result<(Vec<u8>, u8), Error> {
    let mut data = Vec::with_capacity(1027);
    while data.len() <= 8192 {
        match read_byte(w)? {
            Ok(byte) => data.push(byte),
            Err(end) => {
                data.extend_from_slice(&[end, binary(w)?, binary(w)?]);
                if crc16(&data) != 0 {
                    return Err(INVALID);
                }
                data.truncate(data.len() - 3);
                return Ok((data, end));
            }
        }
    }
    Err(INVALID)
}

pub(super) fn send(
    w: &mut Wire<'_>,
    input: &mut fs::File,
    size: u32,
    info: &[u8],
) -> Result<(), Error> {
    send_header(w, REQUEST, 0)?;
    if header(w)?.0 != INIT {
        return Err(INVALID);
    }
    send_header(w, FILE, 1 << 24)?;
    send_packet(w, info, WAIT)?;
    let mut position = 0;
    let mut retries = 0;
    let mut sent_eof = false;
    loop {
        match header(w)? {
            (INIT, _) if sent_eof => break,
            (INIT, _) if position == 0 => {
                retries += 1;
                if retries >= ATTEMPTS {
                    return Err(INVALID);
                }
                continue;
            }
            (POSITION, offset) if offset <= size && offset <= position => {
                retries += 1;
                if retries > ATTEMPTS {
                    return Err(INVALID);
                }
                position = offset;
                input.seek(SeekFrom::Start(position.into()))?;
            }
            (ACK, offset) if offset == position && !sent_eof => retries = 0,
            _ => return Err(INVALID),
        }
        sent_eof = false;
        send_header(w, DATA, position)?;
        let mut buffer = [0; 1024];
        let n = (size - position).min(buffer.len() as u32);
        input.read_exact(&mut buffer[..n as usize])?;
        position += n;
        send_packet(
            w,
            &buffer[..n as usize],
            if position == size { END } else { WAIT },
        )?;
        w.progress(position.into());
        if position == size {
            send_header(w, EOF, size)?;
            sent_eof = true;
        }
    }
    send_header(w, FIN, 0)?;
    if header(w)?.0 != FIN {
        return Err(INVALID);
    }
    w.send(b"OO")
}

pub(super) fn receive(
    w: &mut Wire<'_>,
    out: &mut impl Write,
    expected: Option<u64>,
) -> Result<(), Error> {
    // CANFDX + CANOVIO. Do not advertise CRC-32 or command processing.
    const FLAGS: u32 = 3 << 24;
    send_header(w, INIT, FLAGS)?;
    let mut attempts = 0;
    loop {
        match header(w)? {
            (REQUEST, _) if attempts < ATTEMPTS => {
                send_header(w, INIT, FLAGS)?;
                attempts += 1;
            }
            (FILE, _) => break,
            _ => return Err(INVALID),
        }
    }
    let (info, _) = packet(w)?;
    let size = u32::try_from(w.length(&info, expected)?).map_err(|_| Error::SizeMismatch)?;
    let mut position = 0u32;
    send_header(w, POSITION, position)?;
    let mut retries = 0;
    loop {
        match header(w)? {
            (DATA, offset) if offset == position => loop {
                let (bytes, end) = match packet(w) {
                    Ok(frame) => frame,
                    Err(Error::ModemFailed) if retries < ATTEMPTS => {
                        retries += 1;
                        send_header(w, POSITION, position)?;
                        break;
                    }
                    Err(e) => return Err(e),
                };
                if bytes.len() > (size - position) as usize {
                    return Err(Error::SizeMismatch);
                }
                if bytes.is_empty() && position < size {
                    return Err(INVALID);
                }
                out.write_all(&bytes)?;
                position += bytes.len() as u32;
                w.progress(position.into());
                if matches!(end, QUERY | WAIT) {
                    send_header(w, ACK, position)?;
                }
                if matches!(end, END | WAIT) {
                    break;
                }
            },
            (EOF, offset) if offset == size && position == size => break,
            _ => return Err(INVALID),
        }
    }
    send_header(w, INIT, FLAGS)?;
    if header(w)?.0 != FIN {
        return Err(INVALID);
    }
    send_header(w, FIN, 0)?;
    if [w.byte()?, w.byte()?] != *b"OO" {
        return Err(INVALID);
    }
    Ok(())
}
