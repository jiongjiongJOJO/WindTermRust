use std::{
    io::{self, Write},
    ops::Range,
};

use crossterm::{
    cursor::MoveTo,
    event::{KeyCode, KeyEvent, KeyModifiers},
    queue,
    style::{Attribute, Print, SetAttribute},
};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;
use windterm_terminal::Screen;
use windterm_workbench::{SearchHit, TerminalView, outline, search};

use super::truncate;

const MAX_HITS: usize = 4096;
const MAX_QUERY: usize = 512;

pub(super) enum Dialog {
    Search {
        query: String,
        hits: Vec<SearchHit>,
        index: usize,
    },
    Outline {
        sections: Vec<Range<u64>>,
        index: usize,
    },
    Paste {
        text: String,
        offset: usize,
        width: usize,
        starts: Vec<usize>,
    },
}

pub(super) enum Result {
    Keep,
    Close,
    Send(String),
}

impl Dialog {
    pub fn find() -> Self {
        Self::Search {
            query: String::new(),
            hits: Vec::new(),
            index: 0,
        }
    }

    pub fn outline(screen: &Screen) -> Self {
        Self::Outline {
            sections: outline(screen),
            index: 0,
        }
    }

    pub fn paste(mut text: String) -> Option<Self> {
        if text.len() > 1024 * 1024 {
            return None;
        }
        text.retain(|ch| !ch.is_control() || matches!(ch, '\n' | '\r' | '\t'));
        (!text.is_empty()).then_some(Self::Paste {
            text,
            offset: 0,
            width: 0,
            starts: Vec::new(),
        })
    }

    pub fn paste_query(&mut self, screen: &Screen, text: &str) {
        if let Self::Search { query, hits, index } = self {
            if text.len() <= MAX_QUERY - query.len() && !text.chars().any(char::is_control) {
                query.push_str(text);
                *hits = search(screen, query, MAX_HITS);
                *index = 0;
            }
        }
    }

    pub fn key(&mut self, key: KeyEvent, screen: &Screen, view: &mut TerminalView) -> Result {
        use KeyCode::*;
        if key.code == Esc {
            return Result::Close;
        }
        match self {
            Self::Paste { text, offset, .. } => match key.code {
                Enter => return Result::Send(std::mem::take(text)),
                Down | PageDown => {
                    *offset = offset.saturating_add(if key.code == Down { 1 } else { 10 })
                }
                Up | PageUp => *offset = offset.saturating_sub(if key.code == Up { 1 } else { 10 }),
                Home => *offset = 0,
                End => *offset = usize::MAX,
                _ => {}
            },
            Self::Search { query, hits, index } => {
                match key.code {
                    Enter => {
                        if let Some(hit) = hits.get(*index) {
                            if view.jump_hit(screen, query, hit.clone()) {
                                return Result::Close;
                            }
                        }
                    }
                    Backspace => {
                        if let Some((start, _)) = query.grapheme_indices(true).next_back() {
                            query.truncate(start);
                        }
                    }
                    Char(ch)
                        if !key
                            .modifiers
                            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
                            && !ch.is_control()
                            && query.len() + ch.len_utf8() <= MAX_QUERY =>
                    {
                        query.push(ch);
                    }
                    _ => {
                        select(key.code, index, hits.len());
                        return Result::Keep;
                    }
                }
                *hits = search(screen, query, MAX_HITS);
                *index = 0;
            }
            Self::Outline { sections, index } => match key.code {
                Enter | Char(' ') | Left | Right => {
                    if let Some(section) = sections.get(*index) {
                        if !screen.line_range().contains(&section.start) {
                            *sections = outline(screen);
                            *index = 0;
                        } else if key.code == Enter {
                            view.jump(screen, section.start);
                            return Result::Close;
                        } else {
                            let folded = view.folded_lines(section.start) > 0;
                            if key.code == Char(' ') || (key.code == Left) != folded {
                                view.toggle_fold(section.clone());
                            }
                        }
                    }
                }
                _ => select(key.code, index, sections.len()),
            },
        }
        Result::Keep
    }

    pub fn draw(
        &mut self,
        out: &mut impl Write,
        screen: &Screen,
        view: &TerminalView,
        columns: u16,
        rows: u16,
    ) -> io::Result<()> {
        let width = usize::from(columns);
        let height = usize::from(rows.saturating_sub(3));
        match self {
            Self::Paste {
                text,
                offset,
                width: previous,
                starts,
            } => {
                if *previous != width || starts.is_empty() {
                    *previous = width;
                    *starts = preview_rows(text, width.max(1));
                }
                *offset = (*offset).min(starts.len().saturating_sub(height.max(1)));
                let title = format!(
                    "Paste preview  {}/{}  Enter send  Esc cancel  Up/Down scroll",
                    *offset + 1,
                    starts.len()
                );
                queue!(out, MoveTo(0, 1), Print(truncate(&title, width)))?;
                for (i, &start) in starts.iter().enumerate().skip(*offset).take(height) {
                    let end = starts.get(i + 1).copied().unwrap_or(text.len());
                    let line = text[start..end]
                        .trim_end_matches(['\r', '\n'])
                        .replace('\t', "→");
                    queue!(
                        out,
                        MoveTo(0, (i - *offset) as u16 + 2),
                        Print(truncate(&line, width))
                    )?;
                }
            }
            Self::Search { query, hits, index } => {
                let suffix = if hits.len() == MAX_HITS { "+" } else { "" };
                let label = format!(
                    "Find {}/{}{suffix}  ",
                    position(*index, hits.len()),
                    hits.len()
                );
                let shown = tail(query, width.saturating_sub(label.width()));
                queue!(
                    out,
                    MoveTo(0, 1),
                    Print(truncate(&format!("{label}{shown}"), width))
                )?;
                let start = (*index + 1).saturating_sub(height);
                for (i, hit) in hits.iter().enumerate().skip(start).take(height) {
                    let prefix = format!(
                        "{} {}:{} ",
                        marker(i == *index),
                        hit.line + 1,
                        hit.column + 1
                    );
                    queue!(
                        out,
                        MoveTo(0, (i - start) as u16 + 2),
                        Print(truncate(&prefix, width))
                    )?;
                    if let Some(row) = screen.line(hit.line) {
                        let text = row.text();
                        if text.get(hit.bytes.clone()) == Some(query.as_str()) {
                            draw_hit(out, &text, hit, width.saturating_sub(prefix.width()))?;
                        }
                    }
                }
            }
            Self::Outline { sections, index } => {
                let title = format!(
                    "Outline {}/{}  Space fold  Enter jump  Esc close",
                    position(*index, sections.len()),
                    sections.len()
                );
                queue!(out, MoveTo(0, 1), Print(truncate(&title, width)))?;
                let start = (*index + 1).saturating_sub(height);
                for (i, item) in sections.iter().enumerate().skip(start).take(height) {
                    if let Some(row) = screen.line(item.start) {
                        let sign = if view.folded_lines(item.start) > 0 {
                            "+"
                        } else if item.end - item.start > 1 {
                            "-"
                        } else {
                            " "
                        };
                        let line = format!(
                            "{} {sign} {}  {}",
                            marker(i == *index),
                            item.start + 1,
                            row.text()
                        );
                        queue!(
                            out,
                            MoveTo(0, (i - start) as u16 + 2),
                            Print(truncate(&line, width))
                        )?;
                    }
                }
            }
        }
        Ok(())
    }
}

fn position(index: usize, len: usize) -> usize {
    (index + 1).min(len)
}

fn marker(selected: bool) -> char {
    if selected { '>' } else { ' ' }
}

fn select(code: KeyCode, index: &mut usize, len: usize) {
    if len == 0 {
        return;
    }
    *index = match code {
        KeyCode::Down | KeyCode::Tab => (*index + 1) % len,
        KeyCode::Up | KeyCode::BackTab => (*index + len - 1) % len,
        KeyCode::Home => 0,
        KeyCode::End => len - 1,
        _ => *index,
    }
}

fn tail(text: &str, width: usize) -> &str {
    let mut left = width;
    let mut from = text.len();
    for (start, glyph) in text.grapheme_indices(true).rev() {
        let Some(next) = left.checked_sub(glyph.width()) else {
            break;
        };
        left = next;
        from = start;
    }
    &text[from..]
}

pub(super) fn draw_hit(
    out: &mut impl Write,
    text: &str,
    hit: &SearchHit,
    width: usize,
) -> io::Result<()> {
    let Some(found) = text.get(hit.bytes.clone()) else {
        queue!(out, Print(truncate(text, width)))?;
        return Ok(());
    };
    let before = &text[..hit.bytes.start];
    let left = if before.width() + found.width() <= width {
        before
    } else {
        tail(before, (width / 3).min(width.saturating_sub(found.width())))
    };
    let right = width.saturating_sub(left.width() + found.width());
    queue!(
        out,
        Print(truncate(left, width)),
        SetAttribute(Attribute::Reverse),
        Print(truncate(found, width.saturating_sub(left.width()))),
        SetAttribute(Attribute::Reset),
        Print(truncate(&text[hit.bytes.end..], right))
    )
}

fn preview_rows(text: &str, width: usize) -> Vec<usize> {
    let mut rows = vec![0];
    let mut used = 0;
    for (start, glyph) in text.grapheme_indices(true) {
        if matches!(glyph, "\r" | "\n" | "\r\n") {
            rows.push(start + glyph.len());
            used = 0;
            continue;
        }
        let glyph = if glyph == "\t" { "→" } else { glyph };
        if used > 0 && used + glyph.width() > width {
            rows.push(start);
            used = 0;
        }
        used += glyph.width();
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use windterm_terminal::Terminal;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn preview_preserves_graphemes_and_line_endings_and_filters_controls() {
        assert_eq!(preview_rows("a\r\nb\rc\n", 4), [0, 3, 5, 7]);
        assert_eq!(preview_rows("界e\u{301}界", 3), [0, 6]);
        assert!(Dialog::paste("x".repeat(1024 * 1024 + 1)).is_none());
        let mut paste = Dialog::paste("one\r\ntwo\x1b\n".into()).unwrap();
        let term = Terminal::default();
        let mut view = TerminalView::default();
        assert!(matches!(
            paste.key(key(KeyCode::Char('x')), term.screen(), &mut view),
            Result::Keep
        ));
        assert!(
            matches!(paste.key(key(KeyCode::Enter), term.screen(), &mut view),
            Result::Send(value) if value == "one\r\ntwo\n")
        );
    }

    #[test]
    fn pasted_search_query_is_local_and_enter_validates_the_current_row() {
        let mut term = Terminal::default();
        term.feed("界 one\r\n界 two".as_bytes());
        let mut view = TerminalView::default();
        let mut dialog = Dialog::find();
        dialog.paste_query(term.screen(), "界");
        dialog.key(key(KeyCode::Up), term.screen(), &mut view);
        term.feed(b"\r\x1b[2K");
        assert!(matches!(
            dialog.key(key(KeyCode::Enter), term.screen(), &mut view),
            Result::Keep
        ));
        assert!(view.highlight().is_none());
        assert!(matches!(
            dialog.key(key(KeyCode::Enter), term.screen(), &mut view),
            Result::Close
        ));
        assert_eq!(view.highlight().unwrap().line, 0);
    }
}
