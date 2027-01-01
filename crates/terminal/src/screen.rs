use std::{collections::VecDeque, ops::Range, time::SystemTime};

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::{CellWidth, Modes, Row, Style, TerminalOptions};

/// Coordinates in the visible grid, starting at zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cursor {
    pub row: usize,
    pub column: usize,
}

/// A renderer can read this grid without borrowing the stream parser.
pub struct Screen {
    pub(crate) options: TerminalOptions,
    pub(crate) rows: Vec<Row>,
    pub(crate) history: VecDeque<Row>,
    first_line: u64,
    pub(crate) received: SystemTime,
    pub(crate) cursor: Cursor,
    pub(crate) style: Style,
    pub(crate) margins: Range<usize>,
    // A completed glyph occupies the last column. Even with wrap disabled,
    // combining marks still belong to that glyph, not its left neighbor.
    pub(crate) at_margin: bool,
    saved: Option<(Cursor, Style, bool)>,
    pub(crate) dirty: Option<Range<usize>>,
}

impl Screen {
    pub(crate) fn new(options: TerminalOptions) -> Self {
        Self {
            options,
            rows: vec![Row::blank(options.columns, Style::default()); options.rows],
            history: VecDeque::new(),
            first_line: 0,
            received: SystemTime::UNIX_EPOCH,
            cursor: Cursor::default(),
            style: Style::default(),
            margins: 0..options.rows,
            at_margin: false,
            saved: None,
            dirty: Some(0..options.rows),
        }
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Scrolled-off lines, oldest first. The alternate screen has no history.
    pub fn history(&self) -> &VecDeque<Row> {
        &self.history
    }

    /// Zero-based positions spanning history and viewport. Ordinary scrolling
    /// preserves a line's position until it leaves the bounded history.
    pub fn line_range(&self) -> Range<u64> {
        self.first_line..self.first_line + (self.history.len() + self.rows.len()) as u64
    }

    pub fn line(&self, position: u64) -> Option<&Row> {
        let offset = usize::try_from(position.checked_sub(self.first_line)?).ok()?;
        if offset < self.history.len() {
            self.history.get(offset)
        } else {
            self.rows.get(offset - self.history.len())
        }
    }

    pub fn cursor(&self) -> Cursor {
        self.cursor
    }

    pub fn style(&self) -> Style {
        self.style
    }

    pub fn columns(&self) -> usize {
        self.options.columns
    }

    pub(crate) fn damage(&mut self, rows: Range<usize>) {
        if rows.is_empty() {
            return;
        }
        match &mut self.dirty {
            Some(range) => {
                range.start = range.start.min(rows.start);
                range.end = range.end.max(rows.end);
            }
            None => self.dirty = Some(rows),
        }
    }

    pub(crate) fn resize(&mut self, columns: usize, rows: usize) {
        if self.columns() == columns && self.rows.len() == rows {
            return;
        }
        // Keep the cursor visible. Discard surplus bottom rows before scrolling the top.
        let shift = (self.cursor.row + 1).saturating_sub(rows);
        if shift > 0 {
            self.scroll_up(0..self.rows.len(), shift, true);
            self.cursor.row -= shift;
        }
        self.rows.truncate(rows);
        if columns != self.columns() {
            for row in self.rows.iter_mut().chain(&mut self.history) {
                row.resize(columns);
            }
        }
        self.rows
            .resize_with(rows, || Row::blank(columns, Style::default()));
        let old_columns = self.columns();
        let adjust_column = |pos: &mut Cursor, at_margin: &mut bool| {
            if *at_margin && columns > old_columns {
                pos.column += 1;
            }
            pos.column = pos.column.min(columns - 1);
            *at_margin &= columns == old_columns;
        };
        adjust_column(&mut self.cursor, &mut self.at_margin);
        if let Some((pos, _, at_margin)) = &mut self.saved {
            pos.row = pos.row.saturating_sub(shift).min(rows - 1);
            adjust_column(pos, at_margin);
        }
        self.options.rows = rows;
        self.options.columns = columns;
        self.margins = 0..rows;
        self.dirty = Some(0..rows);
    }

    pub(crate) fn save_cursor(&mut self) {
        self.saved = Some((self.cursor, self.style, self.at_margin));
    }

    pub(crate) fn restore_cursor(&mut self) {
        (self.cursor, self.style, self.at_margin) = self.saved.unwrap_or_default();
    }

    pub(crate) fn move_to(&mut self, row: usize, column: usize) {
        self.cursor = Cursor {
            row: row.min(self.rows.len() - 1),
            column: column.min(self.columns() - 1),
        };
        self.at_margin = false;
    }

    pub(crate) fn relative(&mut self, down: isize, right: isize) {
        let Cursor { row, column } = self.cursor;
        let mut dest = row.saturating_add_signed(down);
        if self.margins.contains(&row) {
            dest = dest.clamp(self.margins.start, self.margins.end - 1);
        }
        self.move_to(dest, column.saturating_add_signed(right));
    }

    pub(crate) fn scroll_up(&mut self, area: Range<usize>, count: usize, record: bool) {
        self.damage(area.clone());
        let count = count.min(area.len());
        let record = record && area == (0..self.rows.len());
        if record {
            let available = self.options.scrollback - self.history.len();
            self.first_line += count.saturating_sub(available) as u64;
        }
        self.rows[area.clone()].rotate_left(count);
        let cols = self.columns();
        for row in &mut self.rows[area.end - count..area.end] {
            if record && self.options.scrollback != 0 {
                let recycled = (self.history.len() == self.options.scrollback)
                    .then(|| self.history.pop_front().unwrap());
                if row.is_compressed() {
                    let fresh = recycled.unwrap_or_else(|| Row::blank(cols, self.style));
                    self.history.push_back(std::mem::replace(row, fresh));
                } else if let Some(packed) = row.packed() {
                    self.history.push_back(packed);
                } else {
                    let fresh = recycled
                        .filter(|r| !r.is_compressed())
                        .unwrap_or_else(|| Row::blank(cols, self.style));
                    self.history.push_back(std::mem::replace(row, fresh));
                }
                // Retire lazy decompression caches incrementally as the viewport moves.
                if self.history.len() > 256 {
                    let index = self.history.len() - 257;
                    self.history[index].discard_cache();
                }
            }
            row.clear(cols, self.style);
        }
    }

    pub(crate) fn scroll_down(&mut self, area: Range<usize>, count: usize) {
        self.damage(area.clone());
        let count = count.min(area.len());
        let cols = self.columns();
        self.rows[area.clone()].rotate_right(count);
        for row in &mut self.rows[area.start..area.start + count] {
            row.clear(cols, self.style);
        }
    }

    pub(crate) fn line_feed(&mut self) {
        self.at_margin = false;
        if self.cursor.row + 1 == self.margins.end {
            self.scroll_up(self.margins.clone(), 1, true);
        } else {
            self.relative(1, 0);
        }
    }

    pub(crate) fn reverse_index(&mut self) {
        self.at_margin = false;
        if self.cursor.row == self.margins.start {
            self.scroll_down(self.margins.clone(), 1);
        } else {
            self.relative(-1, 0);
        }
    }

    pub(crate) fn erase_display(&mut self, kind: u16) {
        let row = self.cursor.row;
        let cols = self.columns();
        let range = match kind {
            0 => {
                self.erase_line(0);
                row + 1..self.rows.len()
            }
            1 => {
                self.erase_line(1);
                0..row
            }
            2 => 0..self.rows.len(),
            3 => {
                self.first_line += self.history.len() as u64;
                self.history.clear();
                return;
            }
            _ => return,
        };
        self.at_margin = false;
        self.damage(range.clone());
        for line in &mut self.rows[range] {
            line.erase(0..cols, self.style);
        }
    }

    pub(crate) fn erase_line(&mut self, kind: u16) {
        let col = self.cursor.column;
        let range = match kind {
            0 => col..self.columns(),
            1 => 0..col + 1,
            2 => 0..self.columns(),
            _ => return,
        };
        self.at_margin = false;
        self.damage(self.cursor.row..self.cursor.row + 1);
        self.rows[self.cursor.row].erase(range, self.style);
    }

    pub(crate) fn print_ascii(&mut self, mut text: &str, modes: Modes) {
        if modes.insert {
            for ch in text.chars() {
                self.print(ch, modes);
            }
            return;
        }
        let cols = self.columns();
        while !text.is_empty() {
            if self.at_margin {
                if modes.auto_wrap {
                    self.cursor.column = 0;
                    self.line_feed();
                } else {
                    // All remaining characters overwrite the same final cell.
                    text = &text[text.len() - 1..];
                }
            }
            let Cursor { row, column } = self.cursor;
            let len = (cols - column).min(text.len());
            self.rows[row].ascii(column, &text[..len], self.style);
            self.rows[row].timestamp.get_or_insert(self.received);
            self.at_margin = column + len == cols;
            self.cursor.column = (column + len).min(cols - 1);
            self.damage(row..row + 1);
            text = &text[len..];
        }
    }

    pub(crate) fn print(&mut self, ch: char, modes: Modes) {
        let row = self.cursor.row;
        if !ch.is_ascii() && self.extend_grapheme(ch, modes) {
            self.damage(row..row + 1);
            return;
        }
        let width = ch.width().unwrap_or(0);
        if width > 0 {
            self.write(ch.encode_utf8(&mut [0; 4]), width, self.style, modes);
        }
    }

    // A grapheme may be split over many calls to feed(). Cap combining runs per cell.
    fn extend_grapheme(&mut self, ch: char, modes: Modes) -> bool {
        let Cursor { row, column } = self.cursor;
        let mut col = if self.at_margin {
            column
        } else if column > 0 {
            column - 1
        } else {
            return false;
        };
        let cells = self.rows[row].cells_mut();
        if cells[col].width == CellWidth::Continuation {
            col -= 1;
        }
        let cell = &mut cells[col];
        if cell.text.is_empty() {
            return false;
        }
        cell.text.push(ch);
        if cell.text.graphemes(true).nth(1).is_some() {
            cell.text.pop();
            return false;
        }
        if cell.text.len() > 128 {
            cell.text.pop();
            return true;
        }
        let width = cell.text.width().clamp(1, 2);
        if (width == 2) != (cell.width == CellWidth::Wide) {
            // Variation selectors can change a previously printed glyph's width.
            if width > self.options.columns
                || (!modes.auto_wrap && col + width > self.options.columns)
            {
                cell.text.pop();
                return true;
            }
            let glyph = std::mem::take(&mut cell.text);
            let style = cell.style;
            let old_width = if cell.width == CellWidth::Wide { 2 } else { 1 };
            if modes.insert {
                self.rows[row].delete(col, old_width, style);
            } else {
                self.rows[row].erase(col..col + old_width, style);
            }
            self.move_to(row, col);
            self.write(&glyph, width, style, modes);
        }
        true
    }

    fn write(&mut self, glyph: &str, width: usize, style: Style, modes: Modes) {
        let cols = self.columns();
        if width > cols {
            return;
        }
        if self.at_margin || self.cursor.column + width > cols {
            if modes.auto_wrap {
                self.cursor.column = 0;
                self.line_feed();
            } else if self.cursor.column + width > cols {
                return;
            }
        }
        let col = self.cursor.column;
        self.damage(self.cursor.row..self.cursor.row + 1);
        let line = &mut self.rows[self.cursor.row];
        if modes.insert {
            line.insert(col, width, style);
        }
        line.put(col, glyph, width == 2, style);
        line.timestamp.get_or_insert(self.received);
        self.at_margin = col + width == cols;
        self.cursor.column = (col + width).min(cols - 1);
    }
}
