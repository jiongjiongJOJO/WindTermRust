use std::{ffi::OsString, net::IpAddr, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    Shell,
    Ssh,
    Sftp,
    Telnet,
    Tcp,
    Tmux,
    Serial,
}

/// Explicit targets. Nothing is opened until Connection::open is called.
/// A missing OpenSSH port leaves the system client's port selection intact.
#[derive(Clone)]
pub enum Endpoint {
    Shell {
        program: Option<PathBuf>,
        args: Vec<OsString>,
    },
    Ssh {
        host: String,
        port: Option<u16>,
    },
    Sftp {
        host: String,
        port: Option<u16>,
    },
    Telnet {
        host: String,
        port: u16,
    },
    Tcp {
        host: String,
        port: u16,
    },
    Serial {
        device: String,
        baud_rate: u32,
    },
}

impl Endpoint {
    pub fn shell() -> Self {
        Self::Shell {
            program: None,
            args: Vec::new(),
        }
    }

    pub fn protocol(&self) -> Protocol {
        match self {
            Self::Shell { .. } => Protocol::Shell,
            Self::Ssh { .. } => Protocol::Ssh,
            Self::Sftp { .. } => Protocol::Sftp,
            Self::Telnet { .. } => Protocol::Telnet,
            Self::Tcp { .. } => Protocol::Tcp,
            Self::Serial { .. } => Protocol::Serial,
        }
    }

    pub fn validate(&self) -> Result<(), Error> {
        let valid = match self {
            Self::Shell { program, args } => {
                program.as_ref().map_or(args.is_empty(), |p| {
                    !p.as_os_str().is_empty() && !p.as_os_str().as_encoded_bytes().contains(&0)
                }) && args.iter().all(|arg| !arg.as_encoded_bytes().contains(&0))
            }
            Self::Serial { device, baud_rate } => {
                *baud_rate != 0
                    && !device.trim().is_empty()
                    && !device.chars().any(char::is_control)
            }
            Self::Ssh { host, port } | Self::Sftp { host, port } => {
                valid_host(host) && *port != Some(0)
            }
            Self::Tcp { host, port } | Self::Telnet { host, port } => {
                valid_host(host) && *port != 0
            }
        };
        if valid {
            Ok(())
        } else {
            Err(Error::InvalidEndpoint)
        }
    }
}

// Accept bare IP literals, DNS names and simple OpenSSH aliases. Keep options,
// URI syntax, file paths and command separators out of the destination argument.
fn valid_host(host: &str) -> bool {
    host.parse::<IpAddr>().is_ok()
        || (host.len() <= 254
            && host
                .strip_suffix('.')
                .unwrap_or(host)
                .split('.')
                .all(|label| {
                    (1..=63).contains(&label.len())
                        && !label.starts_with('-')
                        && !label.ends_with('-')
                        && label
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                }))
}
