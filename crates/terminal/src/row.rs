use std::{ops::Range, time::SystemTime};

use crate::Style;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CellWidth {
    #[default]
    Single,
    Wide,
    Continuation,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    pub(crate) text: String,
    pub width: CellWidth,
    pub style: Style,
}

impl Cell {
    /// The complete grapheme, a space for an erased cell, or "" for a wide glyph's second cell.
    pub fn text(&self) -> &str {
        if self.text.is_empty() && self.width == CellWidth::Single {
            " "
        } else {
            &self.text
        }
    }

    /// Display text, preserving the column width of concealed glyphs.
    pub fn visible_text(&self) -> &str {
        match (self.style.hidden, self.width) {
            (_, CellWidth::Continuation) => "",
            (true, CellWidth::Wide) => "  ",
            (true, CellWidth::Single) => " ",
            _ => self.text(),
        }
    }

    fn blank(style: Style) -> Self {
        Self {
            style: Style {
                background: style.background,
                ..Style::default()
            },
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, Eq)]
pub struct Row {
    pub(crate) cells: Vec<Cell>,
    pub(crate) timestamp: Option<SystemTime>,
}

// Screen equality describes rendered contents, independent of feed timing.
impl PartialEq for Row {
    fn eq(&self, other: &Self) -> bool {
        self.cells == other.cells
    }
}

impl Row {
    pub(crate) fn blank(columns: usize, style: Style) -> Self {
        Self {
            cells: vec![Cell::blank(style); columns],
            timestamp: None,
        }
    }

    /// Receipt time of the first glyph since the row was last cleared.
    pub fn timestamp(&self) -> Option<SystemTime> {
        self.timestamp
    }

    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    /// Plain text for this row, omitting trailing ASCII spaces.
    pub fn text(&self) -> String {
        let mut text = String::new();
        for cell in &self.cells {
            text.push_str(cell.visible_text());
        }
        text.truncate(text.trim_end_matches(' ').len());
        text
    }

    // A cut between a lead and a continuation would leave an invalid half.
    fn split_at(&mut self, boundary: usize, style: Style) {
        if boundary < self.cells.len() && self.cells[boundary].width == CellWidth::Continuation {
            self.cells[boundary - 1..=boundary].fill(Cell::blank(style));
        }
    }

    pub(crate) fn resize(&mut self, columns: usize) {
        self.split_at(columns, Style::default());
        self.cells.resize_with(columns, Cell::default);
    }

    pub(crate) fn erase(&mut self, range: Range<usize>, style: Style) {
        if range == (0..self.cells.len()) {
            self.timestamp = None;
        }
        self.split_at(range.start, style);
        self.split_at(range.end, style);
        let blank = Cell::blank(style);
        for cell in &mut self.cells[range] {
            // Recycle short buffers when a scrollback row returns to the viewport.
            if cell.text.capacity() > 16 {
                cell.text = String::new();
            } else {
                cell.text.clear();
            }
            cell.width = CellWidth::Single;
            cell.style = blank.style;
        }
    }

    pub(crate) fn insert(&mut self, col: usize, count: usize, style: Style) {
        let count = count.min(self.cells.len() - col);
        self.split_at(col, style);
        self.split_at(self.cells.len() - count, style);
        self.cells[col..].rotate_right(count);
        self.cells[col..col + count].fill(Cell::blank(style));
    }

    pub(crate) fn delete(&mut self, col: usize, count: usize, style: Style) {
        let len = self.cells.len();
        let count = count.min(len - col);
        self.erase(col..col + count, style);
        self.cells[col..].rotate_left(count);
    }

    pub(crate) fn put(&mut self, col: usize, glyph: &str, wide: bool, style: Style) {
        let end = col + 1 + usize::from(wide);
        self.split_at(col, style);
        self.split_at(end, style);
        let cell = &mut self.cells[col];
        cell.text.clear();
        cell.text.push_str(glyph);
        cell.style = style;
        cell.width = if wide {
            CellWidth::Wide
        } else {
            CellWidth::Single
        };
        if wide {
            self.cells[col + 1] = Cell {
                text: String::new(),
                width: CellWidth::Continuation,
                style,
            };
        }
    }
}
