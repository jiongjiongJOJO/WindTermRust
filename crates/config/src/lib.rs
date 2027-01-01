//! Validated, bounded TOML configuration with named color themes.

mod store;
pub use store::ConfigFile;
mod theme;
mod workbench;

use std::{
    collections::BTreeMap,
    fmt,
    fs::File,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use theme::ThemeSpec;
use windterm_protocol::{Endpoint, Protocol, Proxy, SshOptions};
use windterm_session::{LogLimits, SessionError, SessionManager};
use windterm_terminal::{TerminalOptions, TerminalType};

pub use theme::{ResolvedColors, Theme};
use workbench::Logging;
pub use workbench::{QuickAction, QuickCommand, WorkbenchSettings};

const MAX_BYTES: usize = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigError {
    Io(io::ErrorKind),
    TooLarge,
    InvalidToml,
    InvalidTerminalSize,
    InvalidConnection,
    InvalidTheme,
    InvalidWorkbench,
    UnknownTheme,
    Session(SessionError),
    SessionLimit,
}

impl From<io::Error> for ConfigError {
    fn from(value: io::Error) -> Self {
        Self::Io(value.kind())
    }
}

impl From<SessionError> for ConfigError {
    fn from(value: SessionError) -> Self {
        Self::Session(value)
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(kind) => write!(f, "configuration I/O error ({kind})"),
            Self::TooLarge => f.write_str("configuration exceeds 1 MiB"),
            Self::InvalidToml => f.write_str("invalid TOML or unsupported configuration field"),
            Self::InvalidConnection => f.write_str("missing or invalid connection settings"),
            Self::InvalidTerminalSize => f.write_str("invalid terminal dimensions or history size"),
            Self::InvalidTheme => f.write_str("invalid theme name or color"),
            Self::InvalidWorkbench => f.write_str("invalid workbench or logging settings"),
            Self::UnknownTheme => f.write_str("unknown theme"),
            Self::Session(e) => write!(f, "invalid session configuration ({e})"),
            Self::SessionLimit => f.write_str("too many sessions or startup cells"),
        }
    }
}

impl std::error::Error for ConfigError {}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct TerminalSpec {
    columns: usize,
    rows: usize,
    scrollback: usize,
    term: String,
}

impl Default for TerminalSpec {
    fn default() -> Self {
        let o = TerminalOptions::default();
        Self {
            columns: o.columns(),
            rows: o.rows(),
            scrollback: o.scrollback(),
            term: o.terminal_type().name().into(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SessionProfile {
    pub id: Option<String>,
    #[serde(default)]
    pub group: String,
    pub theme: Option<String>,
    pub name: String,
    pub protocol: Protocol,
    #[serde(default = "enabled")]
    pub startup: bool,
    pub connection: Option<ConnectionSpec>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectionSpec {
    pub host: Option<String>,
    pub port: Option<u16>,
    pub program: Option<String>,
    pub device: Option<String>,
    pub baud_rate: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    pub tmux_session: Option<String>,
    pub proxy: Option<Proxy>,
    pub ssh: Option<SshOptions>,
}

impl fmt::Debug for ConnectionSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ConnectionSpec { .. }")
    }
}

impl SessionProfile {
    pub fn local() -> Self {
        Self {
            id: None,
            group: String::new(),
            theme: None,
            name: "local".into(),
            protocol: Protocol::Shell,
            startup: true,
            connection: None,
        }
    }

    pub fn reference(&self) -> String {
        match &self.id {
            Some(id) => format!("id/{id}"),
            None => format!("name/{}", self.name),
        }
    }

    /// Offline profiles need no target. All live targets except the default
    /// local shell must be explicitly supplied.
    pub fn endpoint(&self) -> Result<Endpoint, ConfigError> {
        let Some(spec) = &self.connection else {
            return match self.protocol {
                Protocol::Shell => Ok(Endpoint::shell()),
                _ => Err(ConfigError::InvalidConnection),
            };
        };
        if spec.ssh.is_some() && self.protocol != Protocol::Ssh
            || spec.proxy.is_some() && !matches!(self.protocol, Protocol::Tcp | Protocol::Telnet)
            || !spec.args.is_empty() && !matches!(self.protocol, Protocol::Shell | Protocol::Custom)
            || spec.tmux_session.is_some() && self.protocol != Protocol::Tmux
        {
            return Err(ConfigError::InvalidConnection);
        }
        let endpoint = match (
            self.protocol,
            &spec.host,
            spec.port,
            &spec.program,
            &spec.device,
            spec.baud_rate,
        ) {
            (Protocol::Shell, None, None, program, None, None) => Endpoint::Shell {
                program: program.as_ref().map(Into::into),
                args: spec.args.iter().map(Into::into).collect(),
            },
            (Protocol::Custom, None, None, Some(program), None, None) => Endpoint::Custom {
                program: program.into(),
                args: spec.args.iter().map(Into::into).collect(),
            },
            (Protocol::Tmux, None, None, None, None, None) => Endpoint::Tmux {
                name: spec
                    .tmux_session
                    .clone()
                    .ok_or(ConfigError::InvalidConnection)?,
            },
            (Protocol::Serial, None, None, None, Some(device), baud_rate) => Endpoint::Serial {
                device: device.clone(),
                baud_rate: baud_rate.unwrap_or(115200),
            },
            (protocol, Some(host), port, None, None, None) => {
                let host = host.clone();
                match protocol {
                    Protocol::Ssh if spec.ssh.is_some() => Endpoint::SshConfigured {
                        host,
                        port,
                        options: Box::new(spec.ssh.clone().unwrap()),
                    },
                    Protocol::Ssh => Endpoint::Ssh { host, port },
                    Protocol::Tcp | Protocol::Telnet if spec.proxy.is_some() => Endpoint::Proxied {
                        host,
                        telnet: protocol == Protocol::Telnet,
                        proxy: spec.proxy.clone().unwrap(),
                        port: port
                            .or((protocol == Protocol::Telnet).then_some(23))
                            .ok_or(ConfigError::InvalidConnection)?,
                    },
                    Protocol::Sftp => Endpoint::Sftp { host, port },
                    Protocol::Telnet => Endpoint::Telnet {
                        host,
                        port: port.unwrap_or(23),
                    },
                    Protocol::Tcp => Endpoint::Tcp {
                        host,
                        port: port.ok_or(ConfigError::InvalidConnection)?,
                    },
                    _ => return Err(ConfigError::InvalidConnection),
                }
            }
            _ => return Err(ConfigError::InvalidConnection),
        };
        endpoint
            .validate()
            .map_err(|_| ConfigError::InvalidConnection)?;
        Ok(endpoint)
    }
}

fn enabled() -> bool {
    true
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct FileConfig {
    theme: String,
    terminal: TerminalSpec,
    workbench: WorkbenchSettings,
    logging: Logging,
    themes: BTreeMap<String, ThemeSpec>,
    sessions: Vec<SessionProfile>,
}

impl Default for FileConfig {
    fn default() -> Self {
        Self {
            theme: "night".into(),
            terminal: TerminalSpec::default(),
            workbench: WorkbenchSettings::default(),
            logging: Logging::default(),
            themes: BTreeMap::new(),
            sessions: vec![SessionProfile::local()],
        }
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    file: FileConfig,
    base: PathBuf,
    terminal: TerminalOptions,
    themes: BTreeMap<String, Theme>,
}

impl Default for Config {
    fn default() -> Self {
        Self::validate(FileConfig::default()).expect("valid built-in configuration")
    }
}

impl Config {
    pub fn load(path: impl AsRef<Path>) -> Result<Self, ConfigError> {
        let path = path.as_ref();
        let mut bytes = Vec::new();
        File::open(path)?
            .take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > MAX_BYTES {
            return Err(ConfigError::TooLarge);
        }
        let mut config =
            Self::from_toml(std::str::from_utf8(&bytes).map_err(|_| ConfigError::InvalidToml)?)?;
        if let Some(parent) = path.parent() {
            config.base = parent.to_owned();
        }
        Ok(config)
    }

    pub fn from_toml(text: &str) -> Result<Self, ConfigError> {
        if text.len() > MAX_BYTES {
            return Err(ConfigError::TooLarge);
        }
        let file = toml::from_str(text).map_err(|_| ConfigError::InvalidToml)?;
        Self::validate(file)
    }

    pub fn to_toml(&self) -> Result<String, ConfigError> {
        let data = toml::to_string_pretty(&self.file).map_err(|_| ConfigError::InvalidToml)?;
        if data.len() > MAX_BYTES {
            return Err(ConfigError::TooLarge);
        }
        Ok(data)
    }

    /// Write a new TOML file. Existing files are never truncated.
    pub fn save_new(&self, path: impl AsRef<Path>) -> Result<(), ConfigError> {
        let data = self.to_toml()?;
        File::create_new(path)?.write_all(data.as_bytes())?;
        Ok(())
    }

    fn validate(file: FileConfig) -> Result<Self, ConfigError> {
        if !file.workbench.valid()
            || file.logging.limits().is_none()
            || file.logging.directory.as_os_str().is_empty()
        {
            return Err(ConfigError::InvalidWorkbench);
        }
        let t = &file.terminal;
        let terminal = TerminalOptions::new(t.columns, t.rows, t.scrollback)
            .map_err(|_| ConfigError::InvalidTerminalSize)?
            .with_type(TerminalType::new(&t.term).ok_or(ConfigError::InvalidConnection)?);
        let mut themes =
            BTreeMap::from([("night".into(), Theme::NIGHT), ("day".into(), Theme::DAY)]);
        for (name, spec) in &file.themes {
            if name.is_empty()
                || name.len() > 80
                || name.trim() != name
                || name.chars().any(char::is_control)
                || themes.contains_key(name)
            {
                return Err(ConfigError::InvalidTheme);
            }
            themes.insert(name.clone(), spec.build()?);
        }
        if !themes.contains_key(&file.theme) {
            return Err(ConfigError::UnknownTheme);
        }
        if file.sessions.len() > 256
            || file.sessions.iter().filter(|s| s.startup).count() * t.rows * t.columns > 1_048_576
        {
            return Err(ConfigError::SessionLimit);
        }
        let mut ids = std::collections::BTreeSet::new();
        for profile in &file.sessions {
            if profile.group.len() > 120
                || profile.group.chars().any(char::is_control)
                || profile.id.as_ref().is_some_and(|id| {
                    id.is_empty()
                        || id.len() > 80
                        || !id
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
                        || !ids.insert(id)
                })
                || profile
                    .theme
                    .as_ref()
                    .is_some_and(|name| !themes.contains_key(name))
            {
                return Err(ConfigError::InvalidWorkbench);
            }
        }
        let config = Self {
            file,
            base: PathBuf::new(),
            terminal,
            themes,
        };
        // Validate profiles before allocating any grids, using the manager's naming rules.
        config.create_profiles()?;
        Ok(config)
    }

    /// Validate a draft without changing live profiles, theme or base directory.
    pub fn revised(
        &self,
        settings: WorkbenchSettings,
        sessions: Vec<SessionProfile>,
        automatic_log: bool,
    ) -> Result<Self, ConfigError> {
        let mut file = self.file.clone();
        file.sessions = sessions;
        file.workbench = settings;
        file.logging.automatic = automatic_log;
        let mut updated = Self::validate(file)?;
        updated.base.clone_from(&self.base);
        updated.to_toml()?;
        Ok(updated)
    }

    pub fn terminal(&self) -> TerminalOptions {
        self.terminal
    }

    pub fn workbench(&self) -> &WorkbenchSettings {
        &self.file.workbench
    }

    pub fn layout_file(&self) -> Option<PathBuf> {
        self.workbench()
            .layout_file
            .as_ref()
            .map(|path| self.base.join(path))
    }

    pub fn auto_log(&self) -> bool {
        self.file.logging.automatic
    }

    pub fn log_directory(&self) -> PathBuf {
        self.base.join(&self.file.logging.directory)
    }

    pub fn log_limits(&self) -> LogLimits {
        self.file
            .logging
            .limits()
            .expect("validated logging settings")
    }

    pub fn themes(&self) -> impl ExactSizeIterator<Item = (&str, &Theme)> {
        self.themes
            .iter()
            .map(|(name, theme)| (name.as_str(), theme))
    }

    pub fn theme_name(&self) -> &str {
        &self.file.theme
    }

    pub fn theme(&self) -> &Theme {
        &self.themes[&self.file.theme]
    }

    pub fn select_theme(&mut self, name: &str) -> Result<(), ConfigError> {
        if !self.themes.contains_key(name) {
            return Err(ConfigError::UnknownTheme);
        }
        self.file.theme = name.to_owned();
        Ok(())
    }

    pub fn sessions(&self) -> &[SessionProfile] {
        &self.file.sessions
    }

    /// Create idle sessions without opening transports or allocating grids.
    pub fn create_profiles(&self) -> Result<SessionManager, ConfigError> {
        let mut manager = SessionManager::new(self.terminal);
        for profile in &self.file.sessions {
            if profile.connection.is_some() {
                profile.endpoint()?;
            }
            manager.create(&profile.name, profile.protocol)?;
        }
        Ok(manager)
    }

    /// Start enabled profiles in file order and focus the first one.
    pub fn create_sessions(&self) -> Result<SessionManager, ConfigError> {
        let mut manager = self.create_profiles()?;
        let mut selected = false;
        for profile in self.sessions().iter().filter(|p| p.startup) {
            let id = manager.find(&profile.name).ok_or(SessionError::NotFound)?;
            manager.start(id)?;
            if !selected {
                manager.select(id)?;
                selected = true;
            }
        }
        Ok(manager)
    }
}
