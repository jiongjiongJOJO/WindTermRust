//! TERM names and device-attribute replies. Unknown valid TERM names inherit
//! the generic xterm parser. They never select an executable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerminalType {
    bytes: [u8; 64],
    len: u8,
}

impl Default for TerminalType {
    fn default() -> Self {
        Self::new("xterm-256color").unwrap()
    }
}

impl TerminalType {
    pub fn new(name: &str) -> Option<Self> {
        let name = match name {
            "xterm-256-colors" | "xterm-256colors" => "xterm-256color",
            _ => name,
        };
        if name.len() > 64
            || !name.starts_with(|c: char| c.is_ascii_alphanumeric())
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_+.".contains(&b))
        {
            return None;
        }
        let mut bytes = [0; 64];
        bytes[..name.len()].copy_from_slice(name.as_bytes());
        Some(Self {
            bytes,
            len: name.len() as u8,
        })
    }

    pub fn name(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len as usize]).unwrap()
    }

    pub(crate) fn attributes(&self) -> &'static [u8] {
        match self.name() {
            "vt100" => b"\x1b[?1;2c",
            "vt220" => b"\x1b[?62;6c",
            "vt340" => b"\x1b[?63;6c",
            "vt420" => b"\x1b[?64;6c",
            "vt520" => b"\x1b[?65;6c",
            _ => b"\x1b[?1;2c",
        }
    }

    pub(crate) fn monochrome(&self) -> bool {
        matches!(self.name(), "vt100" | "vt220" | "vt420")
    }

    // Report the configured level and seven-bit controls (DECSCL).
    pub(crate) fn conformance_report(&self) -> Option<&'static [u8]> {
        match self.name() {
            "vt420" => Some(b"\x1bP1$r64;1\"p\x1b\\"),
            "vt520" => Some(b"\x1bP1$r65;1\"p\x1b\\"),
            _ => None,
        }
    }
}
