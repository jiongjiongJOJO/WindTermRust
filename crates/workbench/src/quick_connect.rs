use windterm_protocol::{Endpoint, Protocol};
use windterm_session::{SessionError, SessionId, SessionManager};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuickConnectRequest {
    protocol: Protocol,
    host: String,
    port: Option<u16>,
    name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickConnectError {
    InvalidFormat,
    UnsupportedProtocol,
    CredentialsNotAccepted,
    InvalidHost,
    InvalidPort,
    InvalidName,
    Session(SessionError),
}

impl std::fmt::Display for QuickConnectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidFormat => "quick connect expects protocol and host",
            Self::UnsupportedProtocol => "quick connect protocol is unsupported",
            Self::CredentialsNotAccepted => "quick connect does not accept credentials",
            Self::InvalidHost => "quick connect host is invalid",
            Self::InvalidPort => "quick connect port is invalid",
            Self::InvalidName => "quick connect session name is invalid",
            Self::Session(error) => return error.fmt(f),
        })
    }
}

impl std::error::Error for QuickConnectError {}

impl From<SessionError> for QuickConnectError {
    fn from(value: SessionError) -> Self {
        Self::Session(value)
    }
}

impl QuickConnectRequest {
    /// Parse `ssh://host[:port]` or `ssh host[:port]`. User info, paths, and
    /// query strings are rejected so the request never becomes a credential
    /// transport or a shell command.
    pub fn parse(input: &str, name: impl Into<String>) -> Result<Self, QuickConnectError> {
        let name = name.into();
        if name.is_empty()
            || name.trim() != name
            || name.chars().count() > 80
            || name.chars().any(char::is_control)
        {
            return Err(QuickConnectError::InvalidName);
        }
        let input = input.trim();
        let (scheme, target) = if let Some((scheme, target)) = input.split_once("://") {
            (scheme, target)
        } else {
            input
                .split_once(char::is_whitespace)
                .ok_or(QuickConnectError::InvalidFormat)?
        };
        let protocol = match scheme.to_ascii_lowercase().as_str() {
            "ssh" => Protocol::Ssh,
            "sftp" => Protocol::Sftp,
            "tcp" => Protocol::Tcp,
            "telnet" => Protocol::Telnet,
            _ => return Err(QuickConnectError::UnsupportedProtocol),
        };
        if target.is_empty()
            || target.contains('@')
            || target.contains('/')
            || target.contains('?')
            || target.contains('#')
            || target.chars().any(char::is_control)
        {
            return Err(QuickConnectError::CredentialsNotAccepted);
        }
        let (host, port) = parse_target(target, protocol)?;
        let request = Self {
            protocol,
            host,
            port,
            name,
        };
        request.endpoint().map_err(|error| match error {
            windterm_protocol::Error::InvalidEndpoint => QuickConnectError::InvalidHost,
            _ => QuickConnectError::InvalidFormat,
        })?;
        Ok(request)
    }

    pub fn protocol(&self) -> Protocol {
        self.protocol
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    pub fn port(&self) -> Option<u16> {
        self.port
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn endpoint(&self) -> Result<Endpoint, windterm_protocol::Error> {
        let endpoint = match self.protocol {
            Protocol::Ssh => Endpoint::Ssh {
                host: self.host.clone(),
                port: self.port,
            },
            Protocol::Sftp => Endpoint::Sftp {
                host: self.host.clone(),
                port: self.port,
            },
            Protocol::Tcp => Endpoint::Tcp {
                host: self.host.clone(),
                port: self.port.ok_or(windterm_protocol::Error::InvalidEndpoint)?,
            },
            Protocol::Telnet => Endpoint::Telnet {
                host: self.host.clone(),
                port: self.port.unwrap_or(23),
            },
            _ => return Err(windterm_protocol::Error::InvalidEndpoint),
        };
        endpoint.validate().map(|()| endpoint)
    }

    pub fn create_session(
        &self,
        manager: &mut SessionManager,
    ) -> Result<SessionId, QuickConnectError> {
        Ok(manager.create(&self.name, self.protocol)?)
    }
}

fn parse_target(
    target: &str,
    protocol: Protocol,
) -> Result<(String, Option<u16>), QuickConnectError> {
    let (host, port) = if let Some(rest) = target.strip_prefix('[') {
        let end = rest.find(']').ok_or(QuickConnectError::InvalidHost)?;
        let host = &rest[..end];
        let suffix = &rest[end + 1..];
        let port = if suffix.is_empty() {
            None
        } else {
            let port = suffix
                .strip_prefix(':')
                .ok_or(QuickConnectError::InvalidFormat)?
                .parse::<u16>()
                .map_err(|_| QuickConnectError::InvalidPort)?;
            Some(port)
        };
        (host.to_owned(), port)
    } else if target.matches(':').count() == 1 {
        let (host, port) = target.rsplit_once(':').expect("one colon has a split");
        if host.is_empty() {
            return Err(QuickConnectError::InvalidHost);
        }
        (
            host.to_owned(),
            Some(port.parse().map_err(|_| QuickConnectError::InvalidPort)?),
        )
    } else {
        (target.to_owned(), None)
    };
    if matches!(protocol, Protocol::Tcp) && port.is_none() {
        return Err(QuickConnectError::InvalidPort);
    }
    if port == Some(0) {
        return Err(QuickConnectError::InvalidPort);
    }
    Ok((host, port))
}
