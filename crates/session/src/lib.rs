//! Ordered terminal sessions. Only an explicit connect opens a live channel.

mod logging;

use std::{
    collections::BTreeMap,
    fmt, io,
    ops::{Bound, Range},
    path::{Path, PathBuf},
    time::Duration,
};

pub use logging::LogLimits;
use logging::SessionLog;
use windterm_protocol::{Connection, Error as ChannelError, Event};
pub use windterm_protocol::{Endpoint, Protocol};
use windterm_terminal::{Terminal, TerminalOptions};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionEvent {
    Pending,
    Output(usize),
    Closed(Option<u32>),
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
    NotConnected,
    Channel(ChannelError),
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
            Self::NotConnected => "session has no live channel",
            Self::Channel(error) => return error.fmt(f),
        })
    }
}

impl std::error::Error for SessionError {}

enum Buffer {
    Idle,
    Running(Box<Terminal>, Option<Box<Connection>>),
    Stopped(Box<Terminal>),
}

pub struct Session {
    id: SessionId,
    name: String,
    protocol: Protocol,
    options: TerminalOptions,
    buffer: Buffer,
    log: Option<SessionLog>,
    log_failed: bool,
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
            Buffer::Running(..) => SessionState::Running,
            Buffer::Stopped(_) => SessionState::Stopped,
        }
    }

    pub fn is_connected(&self) -> bool {
        matches!(self.buffer, Buffer::Running(_, Some(_)))
    }

    pub fn is_logging(&self) -> bool {
        self.log.is_some()
    }

    pub fn log_failed(&self) -> bool {
        self.log_failed
    }

    fn channel(&mut self) -> Result<&mut Connection, SessionError> {
        match &mut self.buffer {
            Buffer::Running(_, Some(channel)) => Ok(channel),
            Buffer::Running(_, None) => Err(SessionError::NotConnected),
            _ => Err(SessionError::NotRunning),
        }
    }

    fn terminal_mut(&mut self) -> Option<&mut Terminal> {
        match &mut self.buffer {
            Buffer::Idle => None,
            Buffer::Running(term, _) | Buffer::Stopped(term) => Some(term),
        }
    }

    /// Stopping keeps a readable final screen. Idle sessions allocate no screen.
    pub fn terminal(&self) -> Option<&Terminal> {
        match &self.buffer {
            Buffer::Idle => None,
            Buffer::Running(term, _) | Buffer::Stopped(term) => Some(term),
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
                log: None,
                log_failed: false,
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
        session.buffer = Buffer::Running(Box::new(Terminal::new(session.options)), None);
        session.log_failed = false;
        Ok(())
    }

    /// Open before replacing a stopped screen. A failed open preserves the
    /// previous state, including the last frame and selection.
    pub fn connect(&mut self, id: SessionId, endpoint: &Endpoint) -> Result<(), SessionError> {
        let session = self.get_mut(id)?;
        if session.state() == SessionState::Running {
            return Err(SessionError::AlreadyRunning);
        }
        if session.protocol != endpoint.protocol() {
            return Err(SessionError::Channel(ChannelError::InvalidEndpoint));
        }
        let connection =
            Connection::open(endpoint, session.options).map_err(SessionError::Channel)?;
        session.buffer = Buffer::Running(
            Box::new(Terminal::new(session.options)),
            Some(Box::new(connection)),
        );
        session.log_failed = false;
        Ok(())
    }

    pub fn send(&mut self, id: SessionId, bytes: &[u8]) -> Result<(), SessionError> {
        if let Err(error) = self.get_mut(id)?.channel()?.send(bytes) {
            if error != ChannelError::Busy {
                self.stop(id)?;
            }
            return Err(SessionError::Channel(error));
        }
        Ok(())
    }

    /// Feed incoming terminal data directly into the session's parser. EOF
    /// and channel failures stop the session after any queued output.
    pub fn poll(&mut self, id: SessionId, timeout: Duration) -> Result<SessionEvent, SessionError> {
        match self.get_mut(id)?.channel()?.poll(timeout) {
            Ok(Event::Pending) => Ok(SessionEvent::Pending),
            Ok(Event::Data(bytes)) => {
                self.feed(id, &bytes)?;
                let reply = self.get_mut(id)?.terminal_mut().unwrap().take_replies();
                if !reply.is_empty() {
                    self.send(id, &reply)?;
                }
                Ok(SessionEvent::Output(bytes.len()))
            }
            Ok(Event::Closed(code)) => {
                self.stop(id)?;
                Ok(SessionEvent::Closed(code))
            }
            Err(error) => {
                self.stop(id)?;
                Err(SessionError::Channel(error))
            }
        }
    }

    pub fn stop(&mut self, id: SessionId) -> Result<(), SessionError> {
        let session = self.get_mut(id)?;
        if session.state() != SessionState::Running {
            return Err(SessionError::NotRunning);
        }
        if let Buffer::Running(term, _) = std::mem::replace(&mut session.buffer, Buffer::Idle) {
            session.buffer = Buffer::Stopped(term);
        }
        session.log = None;
        Ok(())
    }

    /// Start a separate recording for this run. Repeated starts are idempotent.
    pub fn start_logging(
        &mut self,
        id: SessionId,
        directory: &Path,
        limits: LogLimits,
    ) -> io::Result<PathBuf> {
        let session = self.get_mut(id).map_err(io::Error::other)?;
        if session.state() != SessionState::Running {
            return Err(io::Error::other(SessionError::NotRunning));
        }
        if session.log.is_none() {
            let log = SessionLog::new(directory, id, limits);
            session.log_failed = log.is_err();
            session.log = Some(log?);
        }
        Ok(session.log.as_ref().unwrap().directory.clone())
    }

    pub fn stop_logging(&mut self, id: SessionId) -> Result<(), SessionError> {
        self.get_mut(id)?.log = None;
        Ok(())
    }

    pub fn feed(&mut self, id: SessionId, bytes: &[u8]) -> Result<(), SessionError> {
        let session = self.get_mut(id)?;
        let Buffer::Running(term, _) = &mut session.buffer else {
            return Err(SessionError::NotRunning);
        };
        if let Some(log) = &mut session.log {
            // Storage errors must never take down the live terminal.
            if log.record(term, bytes).is_err() {
                session.log = None;
                session.log_failed = true;
            }
        } else {
            term.feed(bytes);
        }
        Ok(())
    }

    /// Drain VT replies when the transport is owned by a background worker.
    pub fn take_replies(&mut self, id: SessionId) -> Result<Vec<u8>, SessionError> {
        Ok(self
            .get_mut(id)?
            .terminal_mut()
            .ok_or(SessionError::NotRunning)?
            .take_replies())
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
        let next = session
            .options
            .resized(columns, rows)
            .map_err(|_| SessionError::InvalidSize)?;
        if session.is_connected() {
            if let Err(error) = session.channel()?.resize(next) {
                self.stop(id)?;
                return Err(SessionError::Channel(error));
            }
        }
        if let Some(term) = session.terminal_mut() {
            term.resize(columns, rows)
                .map_err(|_| SessionError::InvalidSize)?;
        }
        session.options = next;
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
