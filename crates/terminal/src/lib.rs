//! Incremental VT decoding and transport-independent terminal screen state.
//! A terminal accepts arbitrary byte chunks. All public coordinates are zero-based.

mod model;
mod packed;
mod parser;
mod row;
mod screen;
mod style;

pub use model::TerminalType;
pub use row::{Cell, CellWidth, Row};
pub use screen::{Cursor, Screen};
pub use style::{Color, Rgb, Style};

use std::{fmt, ops::Range, time::SystemTime};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerminalOptions {
    columns: usize,
    rows: usize,
    scrollback: usize,
    kind: TerminalType,
}

impl Default for TerminalOptions {
    fn default() -> Self {
        Self {
            columns: 80,
            rows: 24,
            scrollback: 2000,
            kind: TerminalType::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidSize;

impl fmt::Display for InvalidSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("terminal dimensions or scrollback exceed the supported limits")
    }
}

impl std::error::Error for InvalidSize {}

impl TerminalOptions {
    /// Limit both the immediate viewport allocation and the eventual scrollback.
    pub fn new(columns: usize, rows: usize, scrollback: usize) -> Result<Self, InvalidSize> {
        if !(1..=1024).contains(&columns)
            || !(1..=1024).contains(&rows)
            || scrollback > 100_000
            || columns * rows > 262_144
            || columns * (rows + scrollback) > 4_000_000
        {
            return Err(InvalidSize);
        }
        Ok(Self {
            columns,
            rows,
            scrollback,
            kind: TerminalType::default(),
        })
    }

    pub fn with_type(mut self, kind: TerminalType) -> Self {
        self.kind = kind;
        self
    }

    pub fn terminal_type(&self) -> &TerminalType {
        &self.kind
    }

    pub fn columns(self) -> usize {
        self.columns
    }

    pub fn rows(self) -> usize {
        self.rows
    }

    pub fn scrollback(self) -> usize {
        self.scrollback
    }

    pub fn resized(self, columns: usize, rows: usize) -> Result<Self, InvalidSize> {
        Ok(Self::new(columns, rows, self.scrollback)?.with_type(self.kind))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MouseTracking {
    #[default]
    Off,
    Press,
    Drag,
    Motion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorShape {
    Block,
    Underline,
    Bar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modes {
    pub auto_wrap: bool,
    pub cursor_visible: bool,
    pub cursor_shape: CursorShape,
    pub cursor_blink: bool,
    pub origin: bool,
    pub insert: bool,
    pub newline: bool,
    pub application_cursor: bool,
    pub bracketed_paste: bool,
    pub mouse: MouseTracking,
    pub sgr_mouse: bool,
}

impl Default for Modes {
    fn default() -> Self {
        Self {
            auto_wrap: true,
            cursor_visible: true,
            cursor_shape: CursorShape::Block,
            cursor_blink: true,
            origin: false,
            insert: false,
            newline: false,
            application_cursor: false,
            bracketed_paste: false,
            mouse: MouseTracking::Off,
            sgr_mouse: false,
        }
    }
}

/// The parser and its state are kept together, one instance per running session.
#[derive(Default)]
pub struct Terminal {
    parser: vte::Parser,
    state: State,
}

struct State {
    screen: Screen,
    primary: Option<Screen>,
    modes: Modes,
    title: String,
    tabs: Vec<bool>,
    line_drawing: [bool; 2],
    active_charset: usize,
    transcript: Option<String>,
    ascii: String,
    replies: Vec<u8>,
    // Remaining bytes of the one DECRQSS selector we recognize.
    decscl_query: Option<&'static [u8]>,
}

impl State {
    fn new(options: TerminalOptions) -> Self {
        Self {
            screen: Screen::new(options),
            primary: None,
            modes: Modes::default(),
            title: String::new(),
            line_drawing: [false; 2],
            active_charset: 0,
            transcript: None,
            ascii: String::new(),
            replies: Vec::new(),
            decscl_query: None,
            tabs: (0..options.columns).map(|i| i % 8 == 0).collect(),
        }
    }

    fn options(&self) -> TerminalOptions {
        self.primary.as_ref().unwrap_or(&self.screen).options
    }

    fn alternate(&mut self, enable: bool) {
        let received = self.screen.received;
        if enable && self.primary.is_none() {
            let mut options = self.screen.options;
            options.scrollback = 0;
            self.primary = Some(std::mem::replace(&mut self.screen, Screen::new(options)));
        } else if !enable {
            if let Some(main) = self.primary.take() {
                self.screen = main;
                self.screen.damage(0..self.screen.rows.len());
            }
        }
        self.screen.received = received;
    }
}

impl Default for State {
    fn default() -> Self {
        Self::new(TerminalOptions::default())
    }
}

impl Terminal {
    pub fn new(options: TerminalOptions) -> Self {
        Self {
            parser: vte::Parser::new(),
            state: State::new(options),
        }
    }

    pub fn options(&self) -> TerminalOptions {
        self.state.options()
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        self.feed_at(bytes, SystemTime::now());
    }

    /// Capture printable output during parsing, even when a single read
    /// scrolls through more than the entire history.
    pub fn feed_recorded(&mut self, bytes: &[u8], transcript: &mut String) {
        self.state.transcript = Some(std::mem::take(transcript));
        self.feed(bytes);
        *transcript = self.state.transcript.take().unwrap_or_default();
    }

    pub fn feed_at(&mut self, bytes: &[u8], received: SystemTime) {
        self.state.screen.received = received;
        let old = self.screen().cursor();
        let before = self.modes();
        self.parser.advance(&mut self.state, bytes);
        self.state.flush_ascii();
        let new = self.screen().cursor();
        let after = self.modes();
        if old != new
            || before.cursor_visible != after.cursor_visible
            || before.cursor_shape != after.cursor_shape
            || before.cursor_blink != after.cursor_blink
        {
            self.state
                .screen
                .damage(old.row.min(new.row)..old.row.max(new.row) + 1);
        }
    }

    /// Consume a conservative, half-open range of rows needing repaint.
    /// The first call, resize and screen changes invalidate the entire viewport.
    /// The caller is responsible for full redraws after external theme changes.
    pub fn take_dirty_rows(&mut self) -> Option<Range<usize>> {
        self.state.screen.dirty.take()
    }

    /// Drain bounded DA/DSR responses. Offline users never need a transport.
    pub fn take_replies(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.state.replies)
    }

    pub fn screen(&self) -> &Screen {
        &self.state.screen
    }

    pub fn modes(&self) -> Modes {
        self.state.modes
    }

    pub fn is_alternate(&self) -> bool {
        self.state.primary.is_some()
    }

    pub fn title(&self) -> &str {
        &self.state.title
    }

    /// Preserve the grid without reflowing text. A failed resize leaves both buffers intact.
    pub fn resize(&mut self, columns: usize, rows: usize) -> Result<(), InvalidSize> {
        self.options().resized(columns, rows)?;
        self.state.screen.resize(columns, rows);
        if let Some(primary) = &mut self.state.primary {
            primary.resize(columns, rows);
        }
        let tabs = &mut self.state.tabs;
        tabs.truncate(columns);
        tabs.extend((tabs.len()..columns).map(|i| i % 8 == 0));
        Ok(())
    }

    /// Reset both screen buffers, history, modes and any partially decoded sequence.
    pub fn reset(&mut self) {
        *self = Self::new(self.options());
    }
}
