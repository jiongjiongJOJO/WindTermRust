//! Incremental Telnet NVT codec. Only peer-initiated negotiations are accepted.
//! Subnegotiations are recognized in constant space, even without a terminator.

use windterm_terminal::TerminalOptions;

const IAC: u8 = 255;
const DONT: u8 = 254;
const DO: u8 = 253;
const WONT: u8 = 252;
const WILL: u8 = 251;
const SB: u8 = 250;
const SE: u8 = 240;
const BINARY: u8 = 0;
const ECHO: u8 = 1;
const SGA: u8 = 3;
const TTYPE: u8 = 24;
const NAWS: u8 = 31;

#[derive(Clone, Copy)]
enum State {
    Data,
    Command,
    Option(u8),
    Sub,
    SubCommand,
}

pub(crate) struct Telnet {
    state: State,
    local: [bool; 256],
    remote: [bool; 256],
    after_cr: bool,
    sub: [u8; 2],
    sub_len: usize,
    size: TerminalOptions,
}

impl Telnet {
    pub(crate) fn new(size: TerminalOptions) -> Self {
        Self {
            state: State::Data,
            local: [false; 256],
            remote: [false; 256],
            after_cr: false,
            sub: [0; 2],
            sub_len: 0,
            size,
        }
    }

    pub(crate) fn decode(&mut self, wire: &[u8], data: &mut Vec<u8>, reply: &mut Vec<u8>) {
        for &byte in wire {
            self.state = match (self.state, byte) {
                (State::Data, IAC) => State::Command,
                (State::Data, _) | (State::Command, IAC) => {
                    if !(self.after_cr && byte == 0) {
                        data.push(byte);
                    }
                    self.after_cr = !self.remote[BINARY as usize] && byte == b'\r';
                    State::Data
                }
                (State::Command, WILL | WONT | DO | DONT) => State::Option(byte),
                (State::Command, SB) => {
                    self.sub_len = 0;
                    State::Sub
                }
                (State::Command, _) => State::Data,
                (State::Option(command), option) => {
                    self.negotiate(command, option, reply);
                    State::Data
                }
                (State::Sub, IAC) => State::SubCommand,
                (State::SubCommand, SE) => {
                    if self.local[TTYPE as usize] && self.sub_len == 2 && self.sub == [TTYPE, 1] {
                        reply.extend([IAC, SB, TTYPE, 0]);
                        reply.extend(self.size.terminal_type().name().as_bytes());
                        reply.extend([IAC, SE]);
                    }
                    State::Data
                }
                (State::Sub | State::SubCommand, _) => {
                    if let Some(slot) = self.sub.get_mut(self.sub_len) {
                        *slot = byte;
                    }
                    self.sub_len = (self.sub_len + 1).min(3);
                    State::Sub
                }
            };
        }
    }

    fn negotiate(&mut self, verb: u8, option: u8, reply: &mut Vec<u8>) {
        let local = matches!(verb, DO | DONT);
        let (enabled, supported, yes, no) = if local {
            (
                &mut self.local[option as usize],
                matches!(option, BINARY | SGA | TTYPE | NAWS),
                WILL,
                WONT,
            )
        } else {
            (
                &mut self.remote[option as usize],
                matches!(option, BINARY | SGA | ECHO),
                DO,
                DONT,
            )
        };
        let requested = matches!(verb, WILL | DO);
        if requested == *enabled {
            return;
        }
        *enabled = requested && supported;
        reply.extend([IAC, if *enabled { yes } else { no }, option]);
        if local && option == NAWS && *enabled {
            self.window_size(reply);
        }
    }

    pub(crate) fn resize(&mut self, size: TerminalOptions, reply: &mut Vec<u8>) {
        if self.size != size {
            self.size = size;
            if self.local[NAWS as usize] {
                self.window_size(reply);
            }
        }
    }

    fn window_size(&self, reply: &mut Vec<u8>) {
        reply.extend([IAC, SB, NAWS]);
        for n in [self.size.columns(), self.size.rows()] {
            for byte in (n as u16).to_be_bytes() {
                escaped(byte, reply);
            }
        }
        reply.extend([IAC, SE]);
    }

    /// A send is one input event. Normalize line endings only in NVT mode.
    pub(crate) fn encode(&self, bytes: &[u8]) -> Vec<u8> {
        let mut wire = Vec::with_capacity(bytes.len());
        let mut input = bytes.iter().copied().peekable();
        while let Some(byte) = input.next() {
            match byte {
                b'\r' if !self.local[BINARY as usize] => {
                    wire.push(b'\r');
                    wire.push(if input.next_if_eq(&b'\n').is_some() {
                        b'\n'
                    } else {
                        0
                    });
                }
                b'\n' if !self.local[BINARY as usize] => wire.extend(b"\r\n"),
                b => escaped(b, &mut wire),
            }
        }
        wire
    }
}

fn escaped(byte: u8, out: &mut Vec<u8>) {
    out.push(byte);
    if byte == IAC {
        out.push(IAC);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_chunking_preserves_negotiation_and_escaped_octets() {
        let mut wire = b"Hi\r\0!\r\n".to_vec();
        wire.extend([
            IAC, WILL, ECHO, IAC, WILL, ECHO, IAC, DO, TTYPE, IAC, SB, TTYPE, 1, IAC, SE, IAC,
            WILL, 42, IAC, DO, 42, IAC, IAC, IAC, 241, IAC, WONT, ECHO, IAC, DONT, TTYPE, IAC, SB,
            TTYPE, 1, IAC, SE,
        ]);
        let mut expected = vec![IAC, DO, ECHO, IAC, WILL, TTYPE, IAC, SB, TTYPE, 0];
        expected.extend(b"xterm-256color");
        expected.extend([
            IAC, SE, IAC, DONT, 42, IAC, WONT, 42, IAC, DONT, ECHO, IAC, WONT, TTYPE,
        ]);
        for width in 1..=wire.len() {
            let mut codec = Telnet::new(TerminalOptions::default());
            let (mut data, mut reply) = (Vec::new(), Vec::new());
            for chunk in wire.chunks(width) {
                codec.decode(chunk, &mut data, &mut reply);
            }
            assert_eq!(data, b"Hi\r!\r\n\xff");
            assert_eq!(reply, expected);
        }
    }

    #[test]
    fn excessive_subnegotiation_is_discarded_until_unescaped_end() {
        let mut codec = Telnet::new(TerminalOptions::default());
        let (mut data, mut reply) = (Vec::new(), Vec::new());
        codec.decode(&[IAC, DO, TTYPE, IAC, SB, TTYPE, 1], &mut data, &mut reply);
        codec.decode(&[0; 65536], &mut data, &mut reply);
        codec.decode(&[IAC, IAC, SE, 1, IAC, SE, 2], &mut data, &mut reply);
        assert_eq!(reply, [IAC, WILL, TTYPE]);
        assert_eq!(data, [2]);
    }

    #[test]
    fn binary_mode_is_independent_in_each_direction() {
        let mut codec = Telnet::new(TerminalOptions::default());
        let (mut data, mut reply) = (Vec::new(), Vec::new());
        let input = b"\n\rX\r\n\xff";
        assert_eq!(codec.encode(input), b"\r\n\r\0X\r\n\xff\xff");
        codec.decode(&[IAC, DO, BINARY, 13, 0], &mut data, &mut reply);
        assert_eq!(codec.encode(input), b"\n\rX\r\n\xff\xff");
        codec.decode(&[IAC, WILL, BINARY, 13, 0], &mut data, &mut reply);
        assert_eq!(data, [13, 13, 0]);
        assert_eq!(reply, [IAC, WILL, BINARY, IAC, DO, BINARY]);
    }

    #[test]
    fn naws_escapes_dimensions_and_honors_disable() {
        let mut codec = Telnet::new(TerminalOptions::default());
        let (mut data, mut reply) = (Vec::new(), Vec::new());
        codec.resize(TerminalOptions::new(255, 511, 0).unwrap(), &mut reply);
        assert!(reply.is_empty());
        codec.decode(&[IAC, DO, NAWS, IAC, DO, NAWS], &mut data, &mut reply);
        assert_eq!(
            reply,
            [
                IAC, WILL, NAWS, IAC, SB, NAWS, 0, 255, 255, 1, 255, 255, IAC, SE
            ]
        );
        reply.clear();
        codec.decode(&[IAC, DONT, NAWS], &mut data, &mut reply);
        codec.resize(TerminalOptions::default(), &mut reply);
        assert_eq!(reply, [IAC, WONT, NAWS]);
    }
}
