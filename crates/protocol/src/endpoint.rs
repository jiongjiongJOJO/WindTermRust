use std::{ffi::OsString, net::IpAddr, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Error, Proxy, SshOptions};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    Shell,
    Ssh,
    Sftp,
    Telnet,
    Tcp,
    Tmux,
    Custom,
    Serial,
}

/// Explicit targets. Nothing is opened until Connection::open is called.
/// A missing OpenSSH port leaves the system client's port selection intact.
#[derive(Clone)]
pub enum Endpoint {
    Tmux {
        name: String,
    },
    /// An explicitly configured process speaking a terminal protocol over PTY.
    Custom {
        program: PathBuf,
        args: Vec<OsString>,
    },
    SshConfigured {
        host: String,
        port: Option<u16>,
        options: Box<SshOptions>,
    },
    Proxied {
        host: String,
        port: u16,
        telnet: bool,
        proxy: Proxy,
    },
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
            Self::Tmux { .. } => Protocol::Tmux,
            Self::Custom { .. } => Protocol::Custom,
            Self::SshConfigured { .. } => Protocol::Ssh,
            Self::Proxied { telnet, .. } => {
                if *telnet {
                    Protocol::Telnet
                } else {
                    Protocol::Tcp
                }
            }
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
            Self::Tmux { name } => {
                !name.is_empty()
                    && name.len() <= 80
                    && !name.starts_with('-')
                    && name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
            }
            Self::Custom { program, args } => {
                !program.as_os_str().is_empty()
                    && !program.as_os_str().as_encoded_bytes().contains(&0)
                    && args.len() <= 128
                    && args.iter().all(|a| !a.as_encoded_bytes().contains(&0))
            }
            Self::SshConfigured {
                host,
                port,
                options,
            } => valid_host(host) && *port != Some(0) && options.valid(),
            Self::Proxied {
                host, port, proxy, ..
            } => valid_host(host) && *port != 0 && proxy.valid(),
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
pub(crate) fn valid_host(host: &str) -> bool {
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
