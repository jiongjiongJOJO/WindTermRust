//! Ordered, in-memory sessions. Protocols describe intent. No transport is opened here.

use std::{
    collections::BTreeMap,
    fmt,
    ops::{Bound, Range},
};

use serde::{Deserialize, Serialize};
use windterm_terminal::{Terminal, TerminalOptions};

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

/// Assigned in creation order, never reused by a manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SessionId(u64);

impl SessionId {
    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionState {
    Idle,
    Running,
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionError {
    NotFound,
    InvalidName,
    DuplicateName,
    AlreadyRunning,
    NotRunning,
    InvalidSize,
    LimitReached,
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotFound => "unknown session",
            Self::InvalidName => "invalid session name",
            Self::DuplicateName => "session name already in use",
            Self::AlreadyRunning => "session already running",
            Self::NotRunning => "session is not running",
            Self::InvalidSize => "invalid terminal size",
            Self::LimitReached => "session capacity exceeded",
        })
    }
}

impl std::error::Error for SessionError {}

enum Buffer {
    Idle,
    Running(Box<Terminal>),
    Stopped(Box<Terminal>),
}

pub struct Session {
    id: SessionId,
    name: String,
    protocol: Protocol,
    options: TerminalOptions,
    buffer: Buffer,
}

impl Session {
    pub fn id(&self) -> SessionId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn protocol(&self) -> Protocol {
        self.protocol
    }

    pub fn options(&self) -> TerminalOptions {
        self.options
    }

    pub fn state(&self) -> SessionState {
        match self.buffer {
            Buffer::Idle => SessionState::Idle,
            Buffer::Running(_) => SessionState::Running,
            Buffer::Stopped(_) => SessionState::Stopped,
        }
    }

    fn terminal_mut(&mut self) -> Option<&mut Terminal> {
        match &mut self.buffer {
            Buffer::Idle => None,
            Buffer::Running(term) | Buffer::Stopped(term) => Some(term),
        }
    }

    /// Stopping keeps a readable final screen. Idle sessions allocate no screen.
    pub fn terminal(&self) -> Option<&Terminal> {
        match &self.buffer {
            Buffer::Idle => None,
            Buffer::Running(term) | Buffer::Stopped(term) => Some(term),
        }
    }
}

#[derive(Default)]
pub struct SessionManager {
    defaults: TerminalOptions,
    sessions: BTreeMap<SessionId, Session>,
    selected: Option<SessionId>,
    last_id: u64,
}

impl SessionManager {
    pub fn new(defaults: TerminalOptions) -> Self {
        Self {
            defaults,
            ..Self::default()
        }
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = &Session> {
        self.sessions.values()
    }

    pub fn get(&self, id: SessionId) -> Result<&Session, SessionError> {
        self.sessions.get(&id).ok_or(SessionError::NotFound)
    }

    fn get_mut(&mut self, id: SessionId) -> Result<&mut Session, SessionError> {
        self.sessions.get_mut(&id).ok_or(SessionError::NotFound)
    }

    pub fn find(&self, name: &str) -> Option<SessionId> {
        self.iter().find(|s| s.name == name).map(Session::id)
    }

    pub fn selected(&self) -> Option<SessionId> {
        self.selected
    }

    /// Focus is independent of running state.
    pub fn select(&mut self, id: SessionId) -> Result<(), SessionError> {
        self.get(id)?;
        self.selected = Some(id);
        Ok(())
    }

    fn check_name(&self, name: &str, current: Option<SessionId>) -> Result<(), SessionError> {
        if name.is_empty()
            || name.trim() != name
            || name.chars().count() > 80
            || name.chars().any(char::is_control)
        {
            return Err(SessionError::InvalidName);
        }
        if self.find(name).is_some_and(|other| Some(other) != current) {
            return Err(SessionError::DuplicateName);
        }
        Ok(())
    }

    pub fn create(&mut self, name: &str, protocol: Protocol) -> Result<SessionId, SessionError> {
        self.add(name, protocol, self.defaults)
    }

    fn add(
        &mut self,
        name: &str,
        protocol: Protocol,
        options: TerminalOptions,
    ) -> Result<SessionId, SessionError> {
        self.check_name(name, None)?;
        self.last_id = self
            .last_id
            .checked_add(1)
            .ok_or(SessionError::LimitReached)?;
        let id = SessionId(self.last_id);
        self.sessions.insert(
            id,
            Session {
                id,
                name: name.to_owned(),
                protocol,
                options,
                buffer: Buffer::Idle,
            },
        );
        self.selected.get_or_insert(id);
        Ok(id)
    }

    pub fn rename(&mut self, id: SessionId, name: &str) -> Result<(), SessionError> {
        self.get(id)?;
        self.check_name(name, Some(id))?;
        self.get_mut(id)?.name = name.to_owned();
        Ok(())
    }

    /// Duplicate the profile and current dimensions only, never the terminal contents.
    pub fn duplicate(&mut self, id: SessionId, name: &str) -> Result<SessionId, SessionError> {
        let src = self.get(id)?;
        self.add(name, src.protocol, src.options)
    }

    /// Start a fresh parser and grid, including on restart after stop.
    pub fn start(&mut self, id: SessionId) -> Result<(), SessionError> {
        let session = self.get_mut(id)?;
        if session.state() == SessionState::Running {
            return Err(SessionError::AlreadyRunning);
        }
        session.buffer = Buffer::Running(Box::new(Terminal::new(session.options)));
        Ok(())
    }

    pub fn stop(&mut self, id: SessionId) -> Result<(), SessionError> {
        let session = self.get_mut(id)?;
        if session.state() != SessionState::Running {
            return Err(SessionError::NotRunning);
        }
        if let Buffer::Running(term) = std::mem::replace(&mut session.buffer, Buffer::Idle) {
            session.buffer = Buffer::Stopped(term);
        }
        Ok(())
    }

    pub fn feed(&mut self, id: SessionId, bytes: &[u8]) -> Result<(), SessionError> {
        let Buffer::Running(term) = &mut self.get_mut(id)?.buffer else {
            return Err(SessionError::NotRunning);
        };
        term.feed(bytes);
        Ok(())
    }

    /// Consume this session's pending repaint range, if it has a screen.
    pub fn take_dirty_rows(&mut self, id: SessionId) -> Result<Option<Range<usize>>, SessionError> {
        Ok(self
            .get_mut(id)?
            .terminal_mut()
            .and_then(Terminal::take_dirty_rows))
    }

    pub fn resize(
        &mut self,
        id: SessionId,
        columns: usize,
        rows: usize,
    ) -> Result<(), SessionError> {
        let session = self.get_mut(id)?;
        session.options = if let Some(term) = session.terminal_mut() {
            term.resize(columns, rows)
                .map_err(|_| SessionError::InvalidSize)?;
            term.options()
        } else {
            session
                .options
                .resized(columns, rows)
                .map_err(|_| SessionError::InvalidSize)?
        };
        Ok(())
    }

    /// When closing the selected session, prefer its right neighbor, then its left.
    pub fn close(&mut self, id: SessionId) -> Result<(), SessionError> {
        self.sessions.remove(&id).ok_or(SessionError::NotFound)?;
        if self.selected == Some(id) {
            self.selected = self
                .sessions
                .range((Bound::Excluded(id), Bound::Unbounded))
                .next()
                .or_else(|| self.sessions.last_key_value())
                .map(|(&id, _)| id);
        }
        Ok(())
    }
}
