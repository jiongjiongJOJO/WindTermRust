use std::ops::Range;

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row(pub(crate) Vec<Cell>);

impl Row {
    pub(crate) fn blank(columns: usize, style: Style) -> Self {
        Self(vec![Cell::blank(style); columns])
    }

    pub fn cells(&self) -> &[Cell] {
        &self.0
    }

    /// Plain text for this row, omitting trailing ASCII spaces.
    pub fn text(&self) -> String {
        let mut text = String::new();
        for cell in &self.0 {
            text.push_str(cell.visible_text());
        }
        text.truncate(text.trim_end_matches(' ').len());
        text
    }

    // A cut between a lead and a continuation would leave an invalid half.
    fn split_at(&mut self, boundary: usize, style: Style) {
        if boundary < self.0.len() && self.0[boundary].width == CellWidth::Continuation {
            self.0[boundary - 1..=boundary].fill(Cell::blank(style));
        }
    }

    pub(crate) fn resize(&mut self, columns: usize) {
        self.split_at(columns, Style::default());
        self.0.resize_with(columns, Cell::default);
    }

    pub(crate) fn erase(&mut self, range: Range<usize>, style: Style) {
        self.split_at(range.start, style);
        self.split_at(range.end, style);
        let blank = Cell::blank(style);
        for cell in &mut self.0[range] {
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
        let count = count.min(self.0.len() - col);
        self.split_at(col, style);
        self.split_at(self.0.len() - count, style);
        self.0[col..].rotate_right(count);
        self.0[col..col + count].fill(Cell::blank(style));
    }

    pub(crate) fn delete(&mut self, col: usize, count: usize, style: Style) {
        let len = self.0.len();
        let count = count.min(len - col);
        self.erase(col..col + count, style);
        self.0[col..].rotate_left(count);
    }

    pub(crate) fn put(&mut self, col: usize, glyph: &str, wide: bool, style: Style) {
        let end = col + 1 + usize::from(wide);
        self.split_at(col, style);
        self.split_at(end, style);
        let cell = &mut self.0[col];
        cell.text.clear();
        cell.text.push_str(glyph);
        cell.style = style;
        cell.width = if wide {
            CellWidth::Wide
        } else {
            CellWidth::Single
        };
        if wide {
            self.0[col + 1] = Cell {
                text: String::new(),
                width: CellWidth::Continuation,
                style,
            };
        }
    }
}
