//! Immutable history rows. Consecutive cells of equal style, width and UTF-8
//! length share a descriptor. Even an empty cell differs from a printed space.
use std::sync::OnceLock;

use crate::{Cell, CellWidth, Style};

#[derive(Clone, Debug)]
struct Run {
    count: u16,
    len: u8,
    width: CellWidth,
    style: Style,
}

#[derive(Clone, Debug)]
pub(crate) struct Packed {
    text: String,
    runs: Vec<Run>,
    expanded: OnceLock<Vec<Cell>>,
}

impl Packed {
    // A new line starts as one empty run and an erased suffix. Streaming
    // single-column ASCII can extend it in place, without a cell allocation.
    pub fn blank(columns: usize, erase: Style) -> Box<Self> {
        let run = Run {
            count: 0,
            len: 1,
            width: CellWidth::Single,
            style: erase,
        };
        let suffix = Run {
            count: columns as u16,
            len: 0,
            ..run.clone()
        };
        Box::new(Self {
            text: String::with_capacity(columns),
            runs: vec![run, suffix],
            expanded: OnceLock::new(),
        })
    }

    pub fn append(&mut self, column: usize, ascii: &str, style: Style) -> bool {
        if column != self.text.len() || self.runs.len() != 2 {
            return false;
        }
        let [prefix, suffix] = &mut self.runs[..] else {
            unreachable!()
        };
        if prefix.len != 1
            || prefix.width != CellWidth::Single
            || suffix.len != 0
            || suffix.width != CellWidth::Single
            || (suffix.count as usize) < ascii.len()
        {
            return false;
        }
        if column == 0 {
            prefix.style = style;
        } else if prefix.style != style {
            return false;
        }
        self.expanded.take();
        prefix.count += ascii.len() as u16;
        suffix.count -= ascii.len() as u16;
        self.text.push_str(ascii);
        true
    }

    pub fn clear(&mut self, columns: usize, erase: Style) {
        self.expanded.take();
        self.text.clear();
        self.runs.clear();
        let run = Run {
            count: 0,
            len: 1,
            width: CellWidth::Single,
            style: erase,
        };
        self.runs.push(run.clone());
        self.runs.push(Run {
            count: columns as u16,
            len: 0,
            ..run
        });
    }

    pub fn unpack(mut self) -> Vec<Cell> {
        self.cells();
        self.expanded.take().unwrap()
    }

    pub fn encode(cells: &[Cell], used: usize) -> Option<Box<Self>> {
        if cells.len() < 8 {
            return None;
        }
        let mut text = String::with_capacity(used);
        let mut runs: Vec<Run> = Vec::with_capacity(8);
        for cell in &cells[..used] {
            // The parser bounds a grapheme to 128 bytes.
            let len = cell.text.len() as u8;
            if let Some(last) = runs
                .last_mut()
                .filter(|r| r.len == len && r.width == cell.width && r.style == cell.style)
            {
                last.count += 1;
            } else {
                runs.push(Run {
                    count: 1,
                    len,
                    width: cell.width,
                    style: cell.style,
                });
            }
            text.push_str(&cell.text);
        }
        if let Some(blank) = cells.get(used) {
            runs.push(Run {
                count: (cells.len() - used) as u16,
                len: 0,
                width: CellWidth::Single,
                style: blank.style,
            });
        }
        // Highly fragmented rows are better left in the original representation.
        let cost = size_of::<Self>() + text.capacity() + runs.capacity() * size_of::<Run>();
        (cost < size_of_val(cells)).then(|| {
            Box::new(Self {
                text,
                runs,
                expanded: OnceLock::new(),
            })
        })
    }

    pub fn cells(&self) -> &[Cell] {
        self.expanded.get_or_init(|| {
            let mut cells = Vec::with_capacity(self.runs.iter().map(|r| r.count as usize).sum());
            let mut text = self.text.as_str();
            for run in &self.runs {
                for _ in 0..run.count {
                    let (glyph, rest) = text.split_at(run.len as usize);
                    text = rest;
                    cells.push(Cell {
                        text: glyph.to_owned(),
                        style: run.style,
                        width: run.width,
                    });
                }
            }
            cells
        })
    }

    // Searching and outlining must not materialize the entire scrollback.
    pub fn visible(&self) -> String {
        let mut result = String::with_capacity(self.text.len());
        let mut text = self.text.as_str();
        for run in &self.runs {
            let count = run.count as usize;
            let (chunk, rest) = text.split_at(count * run.len as usize);
            text = rest;
            if run.width == CellWidth::Continuation {
                continue;
            }
            if run.style.hidden || run.len == 0 {
                let columns = if run.width == CellWidth::Wide { 2 } else { 1 };
                result.extend(std::iter::repeat_n(' ', columns * count));
            } else {
                result.push_str(chunk);
            }
        }
        result
    }

    pub fn discard_cache(&mut self) {
        self.expanded.take();
    }
}
