//! Navigation over the terminal's own bounded history and viewport.
//! Folds and highlights are presentation state. No copy of the stream is kept.
use std::{
    collections::BTreeMap,
    ops::Range,
    time::{SystemTime, UNIX_EPOCH},
};

use unicode_width::UnicodeWidthStr;
use windterm_terminal::Screen;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchHit {
    pub line: u64,
    /// Zero-based terminal column, independent of the UTF-8 byte offset.
    pub column: usize,
    pub bytes: Range<usize>,
}

/// Literal, case-sensitive matches, including hidden-by-fold rows. Bound the
/// results even for a single space on a very large screen.
pub fn search(screen: &Screen, query: &str, limit: usize) -> Vec<SearchHit> {
    let mut hits = Vec::new();
    if query.is_empty() || limit == 0 {
        return hits;
    }
    for line in screen.line_range() {
        let text = screen.line(line).unwrap().text();
        let mut offset = 0;
        let mut column = 0;
        for (start, matched) in text.match_indices(query) {
            column += text[offset..start].width();
            hits.push(SearchHit {
                line,
                column,
                bytes: start..start + matched.len(),
            });
            if hits.len() == limit {
                return hits;
            }
            offset = start + matched.len();
            column += matched.width();
        }
    }
    hits
}

/// Sections start at a nonblank paragraph, a heading or a shell prompt.
pub fn outline(screen: &Screen) -> Vec<Range<u64>> {
    let mut sections: Vec<Range<u64>> = Vec::new();
    for line in screen.line_range() {
        let text = screen.line(line).unwrap().text();
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        let heading = text.starts_with('#')
            || text.starts_with("$ ")
            || text.starts_with("> ")
            || text.starts_with("PS ") && text.contains("> ")
            || text
                .split_whitespace()
                .next()
                .is_some_and(|word| word.ends_with('$') || word.ends_with('#'));
        match sections.last_mut() {
            Some(section) if section.end == line && !heading => section.end += 1,
            _ => sections.push(line..line + 1),
        }
    }
    sections
}

pub fn utc_time(at: SystemTime) -> String {
    let s = at.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    format!("{:02}:{:02}:{:02}", s / 3600 % 24, s / 60 % 60, s % 60)
}

#[derive(Default)]
pub struct TerminalView {
    pub timestamps: bool,
    top: Option<u64>,
    folds: BTreeMap<u64, u64>,
    highlight: Option<SearchHit>,
}

impl TerminalView {
    pub fn highlight(&self) -> Option<&SearchHit> {
        self.highlight.as_ref()
    }

    /// Prefer the jump or scroll target over earlier context rows.
    pub fn focused_section(&mut self, screen: &Screen) -> Option<Range<u64>> {
        let visible = self.visible(screen, screen.rows().len());
        let target = self.top.or_else(|| visible.first().copied())?;
        let sections = outline(screen);
        sections
            .iter()
            .find(|s| s.contains(&target) && s.end - s.start > 1)
            .cloned()
            .or_else(|| {
                sections
                    .into_iter()
                    .find(|s| s.end - s.start > 1 && visible.contains(&s.start))
            })
    }

    pub fn following(&self) -> bool {
        self.top.is_none()
    }

    pub fn follow(&mut self) {
        self.top = None;
        self.highlight = None;
    }

    pub fn folded_lines(&self, line: u64) -> u64 {
        self.folds.get(&line).map_or(0, |end| end - line - 1)
    }

    pub fn toggle_fold(&mut self, section: Range<u64>) {
        if self.folds.remove(&section.start).is_none()
            && section.start.saturating_add(1) < section.end
        {
            self.folds
                .retain(|&start, end| *end <= section.start || section.end <= start);
            self.folds.insert(section.start, section.end);
        }
        self.top = Some(section.start);
        self.highlight = None;
    }

    pub fn jump(&mut self, screen: &Screen, line: u64) -> bool {
        if screen.line(line).is_none() {
            return false;
        }
        self.folds
            .retain(|&start, end| !(start < line && line < *end));
        self.top = Some(line);
        self.highlight = None;
        true
    }

    pub fn jump_hit(&mut self, screen: &Screen, query: &str, hit: SearchHit) -> bool {
        if screen
            .line(hit.line)
            .is_some_and(|row| row.text().get(hit.bytes.clone()) == Some(query))
            && self.jump(screen, hit.line)
        {
            self.highlight = Some(hit);
            true
        } else {
            false
        }
    }

    fn previous(&self, line: u64) -> u64 {
        match self.folds.range(..line).next_back() {
            Some((&start, &end)) if line <= end => start,
            _ => line.saturating_sub(1),
        }
    }

    fn next(&self, line: u64) -> u64 {
        self.folds.get(&line).copied().unwrap_or(line + 1)
    }

    fn tail(&self, range: &Range<u64>, height: usize) -> u64 {
        let mut first = range.end;
        for _ in 0..height.max(1) {
            if first <= range.start {
                break;
            }
            first = self.previous(first).max(range.start);
        }
        first
    }

    pub fn scroll(&mut self, screen: &Screen, delta: isize, height: usize) {
        let range = screen.line_range();
        let tail = self.tail(&range, height);
        let mut first = self.top.unwrap_or(tail).clamp(range.start, tail);
        for _ in 0..delta.unsigned_abs() {
            if delta < 0 && first > range.start {
                first = self.previous(first).max(range.start);
            } else if delta > 0 && first < tail {
                first = self.next(first);
            } else {
                break;
            }
        }
        self.top = (first < tail).then_some(first);
        self.highlight = None;
    }

    /// Return the physical row positions to draw. The anchor remains stable
    /// while output arrives, including when the history is already full.
    pub fn visible(&mut self, screen: &Screen, height: usize) -> Vec<u64> {
        let range = screen.line_range();
        self.folds
            .retain(|&start, end| range.contains(&start) && *end <= range.end);
        let tail = self.tail(&range, height);
        let mut first = self.top.unwrap_or(tail).clamp(range.start, tail);
        let mut lines = Vec::new();
        while first < range.end && lines.len() < height {
            lines.push(first);
            first = self.next(first);
        }
        lines
    }
}
