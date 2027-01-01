use std::{ops::Range, time::SystemTime};

use crate::{Style, packed::Packed};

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

#[derive(Clone, Debug)]
pub struct Row {
    cells: Vec<Cell>,
    // Columns beyond this bound are uniformly erased.
    used: usize,
    packed: Option<Box<Packed>>,
    pub(crate) timestamp: Option<SystemTime>,
}

// Screen equality describes rendered contents, independent of feed timing.
impl Eq for Row {}

impl PartialEq for Row {
    fn eq(&self, other: &Self) -> bool {
        self.cells() == other.cells()
    }
}

impl Row {
    pub(crate) fn blank(columns: usize, style: Style) -> Self {
        if columns >= 8 {
            return Self {
                cells: Vec::new(),
                used: 0,
                timestamp: None,
                packed: Some(Packed::blank(columns, Cell::blank(style).style)),
            };
        }
        Self {
            cells: vec![Cell::blank(style); columns],
            used: 0,
            timestamp: None,
            packed: None,
        }
    }

    /// Receipt time of the first glyph since the row was last cleared.
    pub fn timestamp(&self) -> Option<SystemTime> {
        self.timestamp
    }

    pub fn cells(&self) -> &[Cell] {
        self.packed.as_ref().map_or(&self.cells, |p| p.cells())
    }

    pub fn is_compressed(&self) -> bool {
        self.packed.is_some()
    }

    pub(crate) fn cells_mut(&mut self) -> &mut [Cell] {
        if let Some(packed) = self.packed.take() {
            self.cells = packed.unpack();
        }
        &mut self.cells
    }

    pub(crate) fn ascii(&mut self, column: usize, text: &str, style: Style) {
        let end = column + text.len();
        self.used = self.used.max(end);
        if self
            .packed
            .as_mut()
            .is_some_and(|p| p.append(column, text, style))
        {
            return;
        }
        self.cells_mut();
        self.split_at(column, style);
        self.split_at(end, style);
        for (cell, byte) in self.cells[column..end].iter_mut().zip(text.bytes()) {
            cell.text.clear();
            cell.text.push(char::from(byte));
            cell.style = style;
            cell.width = CellWidth::Single;
        }
    }

    pub(crate) fn clear(&mut self, columns: usize, style: Style) {
        if let Some(packed) = &mut self.packed {
            packed.clear(columns, Cell::blank(style).style);
            self.timestamp = None;
            self.used = 0;
        } else {
            self.erase(0..columns, style);
        }
    }

    pub(crate) fn packed(&self) -> Option<Self> {
        Some(Self {
            cells: Vec::new(),
            used: self.used,
            packed: Some(Packed::encode(&self.cells, self.used)?),
            timestamp: self.timestamp,
        })
    }

    pub(crate) fn discard_cache(&mut self) {
        if let Some(packed) = &mut self.packed {
            packed.discard_cache();
        }
    }

    /// Plain text for this row, omitting trailing ASCII spaces.
    pub fn text(&self) -> String {
        let mut text = if let Some(packed) = &self.packed {
            packed.visible()
        } else {
            let mut plain = String::with_capacity(self.cells.len());
            for cell in &self.cells {
                plain.push_str(cell.visible_text());
            }
            plain
        };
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
        let packed = self.is_compressed();
        self.cells_mut();
        self.split_at(columns, Style::default());
        self.cells.resize_with(columns, Cell::default);
        self.used = columns;
        if packed {
            if let Some(compressed) = self.packed() {
                *self = compressed;
            }
        }
    }

    pub(crate) fn erase(&mut self, mut range: Range<usize>, style: Style) {
        self.cells_mut();
        if range == (0..self.cells.len()) {
            self.timestamp = None;
            if self
                .cells
                .get(self.used)
                .is_some_and(|c| c.style.background == style.background)
            {
                range.end = self.used;
            }
            self.used = 0;
        } else {
            self.used = self.used.max(range.end);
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
        self.cells_mut();
        let count = count.min(self.cells.len() - col);
        self.split_at(col, style);
        self.split_at(self.cells.len() - count, style);
        self.used = self.cells.len();
        self.cells[col..].rotate_right(count);
        self.cells[col..col + count].fill(Cell::blank(style));
    }

    pub(crate) fn delete(&mut self, col: usize, count: usize, style: Style) {
        self.cells_mut();
        let len = self.cells.len();
        let count = count.min(len - col);
        self.erase(col..col + count, style);
        self.used = self.cells.len();
        self.cells[col..].rotate_left(count);
    }

    pub(crate) fn put(&mut self, col: usize, glyph: &str, wide: bool, style: Style) {
        self.cells_mut();
        let end = col + 1 + usize::from(wide);
        self.used = self.used.max(end);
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
