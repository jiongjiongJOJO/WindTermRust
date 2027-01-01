use super::*;

const SOH: u8 = 1;
const STX: u8 = 2;
const EOT: u8 = 4;
const ACK: u8 = 6;
const NAK: u8 = 21;
const CRC: u8 = b'C';

fn signal(w: &mut Wire<'_>) -> Result<u8, Error> {
    for _ in 0..256 {
        match w.byte()? {
            CAN => return Err(Error::Cancelled),
            b @ (ACK | NAK | CRC | SOH | STX | EOT) => return Ok(b),
            _ => {}
        }
    }
    Err(INVALID)
}

fn handshake(w: &mut Wire<'_>) -> Result<bool, Error> {
    match signal(w)? {
        CRC => Ok(true),
        NAK => Ok(false),
        _ => Err(INVALID),
    }
}

fn acknowledged(w: &mut Wire<'_>, frame: &[u8]) -> Result<(), Error> {
    for _ in 0..ATTEMPTS {
        w.send(frame)?;
        match signal(w) {
            Ok(ACK) => return Ok(()),
            Ok(NAK | CRC) | Err(TIMEOUT) => {}
            Err(e) => return Err(e),
            _ => return Err(INVALID),
        }
    }
    Err(INVALID)
}

fn block(w: &mut Wire<'_>, number: u8, data: &[u8], pad: u8, crc: bool) -> Result<(), Error> {
    let mut frame = vec![if data.len() <= 128 { SOH } else { STX }, number, !number];
    frame.extend_from_slice(data);
    frame.resize(3 + if data.len() <= 128 { 128 } else { 1024 }, pad);
    if crc {
        frame.extend_from_slice(&crc16(&frame[3..]).to_be_bytes());
    } else {
        frame.push(frame[3..].iter().copied().fold(0, u8::wrapping_add));
    }
    acknowledged(w, &frame)
}

pub(super) fn send(
    w: &mut Wire<'_>,
    input: &mut impl Read,
    size: u64,
    info: Option<&[u8]>,
) -> Result<(), Error> {
    let mut crc = handshake(w)?;
    if let Some(info) = info {
        block(w, 0, info, 0, crc)?;
        crc = handshake(w)?;
    }
    let mut number = 1u8;
    let mut sent = 0;
    let mut buffer = [0; 1024];
    while sent < size {
        let limit = if info.is_some() { 1024 } else { 128 };
        let n = (size - sent).min(limit) as usize;
        input.read_exact(&mut buffer[..n])?;
        block(w, number, &buffer[..n], 0x1a, crc)?;
        sent += n as u64;
        w.progress(sent);
        number = number.wrapping_add(1);
    }
    acknowledged(w, &[EOT])?;
    if info.is_some() {
        let crc = handshake(w)?;
        block(w, 0, &[], 0, crc)?;
    }
    Ok(())
}

fn read_block(w: &mut Wire<'_>, number: u8, initial: bool) -> Result<Option<Vec<u8>>, Error> {
    let mut reply = if initial { CRC } else { ACK };
    for _ in 0..ATTEMPTS {
        w.send(&[reply])?;
        let len = match signal(w) {
            Ok(SOH) => 128,
            Ok(STX) => 1024,
            Ok(EOT) => return Ok(None),
            Err(TIMEOUT) => continue,
            Err(e) => return Err(e),
            _ => return Err(INVALID),
        };
        let seq = w.byte()?;
        let inverse = w.byte()?;
        let mut data = vec![0; len];
        for b in &mut data {
            *b = w.byte()?;
        }
        let received = u16::from_be_bytes([w.byte()?, w.byte()?]);
        if seq != !inverse || crc16(&data) != received {
            reply = NAK;
        } else if seq == number {
            return Ok(Some(data));
        } else if seq == number.wrapping_sub(1) && !initial {
            // The previous ACK may have been lost.
            reply = ACK;
        } else {
            return Err(INVALID);
        }
    }
    Err(INVALID)
}

pub(super) fn receive(
    w: &mut Wire<'_>,
    out: &mut impl Write,
    y: bool,
    mut size: Option<u64>,
) -> Result<(), Error> {
    if y {
        let info = read_block(w, 0, true)?.ok_or(INVALID)?;
        size = Some(w.length(&info, size)?);
        w.send(&[ACK])?;
    }
    let mut number = 1u8;
    let mut written = 0u64;
    while let Some(data) = read_block(w, number, written == 0)? {
        if size == Some(written) {
            return Err(Error::SizeMismatch);
        }
        let n = size.map_or(data.len(), |s| {
            (s - written).min(data.len() as u64) as usize
        });
        out.write_all(&data[..n])?;
        written += n as u64;
        w.progress(written);
        number = number.wrapping_add(1);
    }
    if size.is_some_and(|n| n != written) {
        return Err(Error::SizeMismatch);
    }
    w.send(&[ACK])?;
    if y {
        let end = read_block(w, 0, true)?.ok_or(INVALID)?;
        if end[0] != 0 {
            return Err(INVALID);
        }
        w.send(&[ACK])?;
    } else {
        w.control.total.store(written, Ordering::Relaxed);
    }
    Ok(())
}
