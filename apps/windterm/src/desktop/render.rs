use std::{
    io::{self, Write},
    ops::Range,
};

use crossterm::{
    cursor::MoveTo,
    queue,
    style::{Attribute, Color, Print, SetAttribute, SetBackgroundColor, SetForegroundColor},
    terminal::{Clear, ClearType},
};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;
use windterm_config::QuickAction;
use windterm_workbench::{PaneArea, TabId, utc_time};

use super::{Desktop, dialog::draw_hit, menu::label};
use windterm_config::Theme;
use windterm_terminal::{Rgb, Row};

pub(super) enum Target {
    Action(QuickAction),
    Tab(TabId),
    Session(super::SessionId),
}

pub(super) struct Hotspot {
    x: Range<u16>,
    y: Range<u16>,
    pub target: Target,
}

impl Hotspot {
    pub fn contains(&self, x: u16, y: u16) -> bool {
        self.x.contains(&x) && self.y.contains(&y)
    }
}

pub(super) fn truncate(text: &str, width: usize) -> String {
    let mut left = width;
    let mut shown = String::new();
    for glyph in text.graphemes(true) {
        let glyph = if glyph.chars().any(char::is_control) {
            "�"
        } else {
            glyph
        };
        let Some(next) = left.checked_sub(glyph.width()) else {
            break;
        };
        left = next;
        shown.push_str(glyph);
    }
    shown
}

fn color(Rgb(r, g, b): Rgb) -> Color {
    Color::Rgb { r, g, b }
}

fn styled(
    out: &mut impl Write,
    row: &Row,
    theme: &Theme,
    columns: usize,
    selection: Option<Range<usize>>,
) -> io::Result<()> {
    let mut previous = None;
    for (index, cell) in row.cells().iter().take(columns).enumerate() {
        let mut style = cell.style;
        if selection.as_ref().is_some_and(|s| s.contains(&index)) {
            style.inverse = !style.inverse;
        }
        if previous != Some(style) {
            let resolved = theme.resolve(style);
            queue!(
                out,
                SetAttribute(Attribute::Reset),
                SetForegroundColor(color(resolved.foreground)),
                SetBackgroundColor(color(resolved.background))
            )?;
            if style.bold {
                queue!(out, SetAttribute(Attribute::Bold))?;
            }
            if style.underline {
                queue!(out, SetAttribute(Attribute::Underlined))?;
            }
            if style.italic {
                queue!(out, SetAttribute(Attribute::Italic))?;
            }
            previous = Some(style);
        }
        queue!(out, Print(cell.visible_text()))?;
    }
    queue!(out, SetAttribute(Attribute::Reset))
}

impl Desktop<'_> {
    pub(super) fn draw(&mut self, out: &mut impl Write) -> io::Result<()> {
        let (cols, rows) = self.size;
        self.hotspots.clear();
        let theme = self
            .config
            .themes()
            .find(|(name, _)| *name == self.theme)
            .unwrap()
            .1;
        queue!(
            out,
            SetAttribute(Attribute::Reset),
            SetBackgroundColor(color(theme.background)),
            SetForegroundColor(color(theme.foreground))
        )?;
        queue!(
            out,
            Clear(ClearType::All),
            MoveTo(0, 0),
            SetAttribute(Attribute::Bold)
        )?;
        if cols < 8 || rows < 5 {
            queue!(
                out,
                Print(truncate("Window too small", cols.into())),
                SetAttribute(Attribute::Reset)
            )?;
            return out.flush();
        }
        if let Some(picker) = &self.picker {
            picker.draw(out, cols, rows, self.zh)?;
            return out.flush();
        }
        if self.locked {
            let message = if self.zh {
                "已锁定  Ctrl+L 解锁"
            } else {
                "Locked  Ctrl+L unlock"
            };
            queue!(
                out,
                MoveTo(0, rows / 2),
                Print(truncate(message, cols.into()))
            )?;
            return out.flush();
        }
        if let Some(menu) = &self.menu {
            menu.draw(out, cols, rows, self.zh)?;
            return out.flush();
        }
        let mut x = 0;
        for tab in self.layout.tabs().filter(|_| !self.focus) {
            let title = if self.layout.active_tab() == Some(tab.id()) {
                format!("[{}] ", tab.title())
            } else {
                format!(" {}  ", tab.title())
            };
            let title = truncate(&title, (cols - x).into());
            let end = x + title.width() as u16;
            let tint = tab
                .color()
                .map_or(color(theme.foreground), |[r, g, b]| Color::Rgb { r, g, b });
            queue!(out, SetForegroundColor(tint), Print(title))?;
            self.hotspots.push(Hotspot {
                x: x..end,
                y: 0..1,
                target: Target::Tab(tab.id()),
            });
            x = end;
            if x == cols {
                break;
            }
        }
        queue!(out, SetAttribute(Attribute::Reset))?;
        let id = self.active();
        let view = &self.views[&id];
        let session = self.sessions.get(id).unwrap();
        if view.files.visible {
            view.files.draw(out, cols, rows)?;
            return out.flush();
        }
        if let Some(dialog) = &mut self.dialog {
            dialog.draw(
                out,
                session.terminal().unwrap().screen(),
                &view.content,
                cols,
                rows,
            )?;
            queue!(
                out,
                MoveTo(0, rows - 1),
                Print(truncate(
                    "Up/Down select  Enter confirm  Esc cancel",
                    cols.into()
                ))
            )?;
            return out.flush();
        }
        x = 0;
        for (i, &action) in self
            .config
            .workbench()
            .quick_bar
            .iter()
            .enumerate()
            .filter(|_| !self.focus)
        {
            let button = format!("F{} {} ", i + 1, label(action, self.zh));
            let end = x + button.width() as u16;
            if end > cols {
                break;
            }
            let enabled = match action {
                QuickAction::Log => session.is_logging(),
                QuickAction::Timestamps => view.content.timestamps,
                _ => false,
            };
            if enabled {
                queue!(out, SetAttribute(Attribute::Reverse))?;
            }
            queue!(
                out,
                MoveTo(x, 1),
                Print(button),
                SetAttribute(Attribute::Reset)
            )?;
            self.hotspots.push(Hotspot {
                x: x..end,
                y: 1..2,
                target: Target::Action(action),
            });
            x = end;
        }
        let sidebar = self.sidebar();
        let areas = self.areas();
        if sidebar > 0 {
            let gutter = areas
                .iter()
                .filter(|&&area| area.x == 0)
                .map(|&area| self.clock_width(area))
                .max()
                .unwrap_or(0);
            for (i, (depth, item)) in self
                .tree
                .visible()
                .into_iter()
                .take((rows - 3).into())
                .enumerate()
            {
                let sign = if item.is_folder() {
                    '+'
                } else if item.session() == Some(id) {
                    '>'
                } else {
                    '-'
                };
                if let Some(id) = item.session() {
                    self.hotspots.push(Hotspot {
                        x: 0..sidebar - gutter,
                        y: i as u16 + 2..i as u16 + 3,
                        target: Target::Session(id),
                    });
                }
                let name = format!("{}{sign} {}", "  ".repeat(depth), item.name());
                queue!(
                    out,
                    MoveTo(0, i as u16 + 2),
                    Print(truncate(&name, (sidebar - gutter - 1).into()))
                )?;
            }
        }
        for area in areas {
            self.draw_pane(out, area)?;
        }
        if let Some(id) = self.shell.filter(|_| self.shell_height() > 0) {
            let y = rows - 1 - self.shell_height();
            queue!(
                out,
                MoveTo(0, y),
                SetAttribute(Attribute::Reverse),
                Print(truncate("Shell  Esc return", cols.into())),
                SetAttribute(Attribute::Reset)
            )?;
            for (i, row) in self
                .sessions
                .get(id)
                .unwrap()
                .terminal()
                .unwrap()
                .screen()
                .rows()
                .iter()
                .take(usize::from(self.shell_height() - 1))
                .enumerate()
            {
                queue!(out, MoveTo(0, y + i as u16 + 1))?;
                styled(out, row, theme, cols.into(), None)?;
            }
        }
        let editor = self.views[&id].editor.as_ref().map(super::Editor::status);
        let status = if self.shell_open {
            "Shell  Esc return"
        } else if let Some(text) = &editor {
            text
        } else if let Some(notice) = self.notice {
            notice
        } else if self.sync.contains(&id) {
            "Sync input enabled  Ctrl+P  Sync input"
        } else if !self.pending.is_empty() {
            "Sending..."
        } else if self.sessions.get(id).unwrap().log_failed() {
            "Log write failed"
        } else if !self.views[&id].content.following() {
            "Esc live  Shift+PgUp/PgDn scroll  Ctrl+F find"
        } else if self.zh {
            "Ctrl+P 命令  Ctrl+E 文件  Ctrl+] 退出  Ctrl+Tab 下一页  Ctrl+S 分屏"
        } else {
            "Ctrl+E files  Ctrl+] close  Ctrl+P commands  Ctrl+Tab next  Ctrl+S split  Ctrl+W close tab"
        };
        queue!(
            out,
            MoveTo(0, rows - 1),
            Print(truncate(status, cols.into()))
        )?;
        out.flush()
    }

    fn draw_pane(&mut self, out: &mut impl Write, area: PaneArea) -> io::Result<()> {
        let id = self.session(area.tab);
        let x = self.sidebar() + area.x;
        let y = self.header_height() + area.y;
        let clock = self.clock_width(area);
        let start = if self.clock_in_sidebar(area) {
            x - clock
        } else {
            x
        };
        let columns = self.text_columns(area);
        self.hotspots.push(Hotspot {
            x: start..x + area.width,
            y: y..y + area.height,
            target: Target::Tab(area.tab),
        });
        let width = usize::from(area.width.saturating_sub(1));
        let session = self.sessions.get(id).unwrap();
        let screen = session.terminal().unwrap().screen();
        let theme = self
            .config
            .themes()
            .find(|(name, _)| *name == self.theme)
            .unwrap()
            .1;
        let pair = if self.views[&id].pair {
            windterm_workbench::matching_pair(screen, &self.config.workbench().delimiters)
        } else {
            None
        };
        let view = &mut self.views.get_mut(&id).unwrap().content;
        let focus = if self.layout.active_pane() == Some(area.pane) {
            '>'
        } else {
            ' '
        };
        let recording = if session.log_failed() {
            " [log error]"
        } else if session.is_logging() {
            " [REC]"
        } else {
            ""
        };
        let title = format!("{focus}{recording} {}", session.name());
        queue!(
            out,
            MoveTo(x, y),
            SetAttribute(Attribute::Reverse),
            Print(truncate(&title, width)),
            SetAttribute(Attribute::Reset)
        )?;
        let height = usize::from(area.height.saturating_sub(1));
        for (offset, line) in view.visible(screen, height).into_iter().enumerate() {
            let row = screen.line(line).unwrap();
            let mut left = columns;
            let row_y = y + offset as u16 + 1;
            if let Some(time) = row.timestamp().filter(|_| clock != 0) {
                queue!(
                    out,
                    MoveTo(start, row_y),
                    SetAttribute(Attribute::Dim),
                    Print(utc_time(time)),
                    SetAttribute(Attribute::Reset)
                )?;
            }
            queue!(out, MoveTo(start + clock, row_y))?;
            let count = view.folded_lines(line);
            if count != 0 {
                let badge = truncate(&format!("[+{count}] "), left);
                left -= badge.len();
                queue!(
                    out,
                    SetAttribute(Attribute::Bold),
                    Print(badge),
                    SetAttribute(Attribute::Reset)
                )?;
            }
            if let Some(hit) = view.highlight().filter(|hit| hit.line == line) {
                draw_hit(out, &row.text(), hit, left)?;
            } else {
                let selection = self
                    .selection
                    .filter(|s| s.id == id && s.anchor != s.end)
                    .and_then(|s| s.columns(line, columns));
                styled(out, row, theme, left, selection)?;
                for hit in pair
                    .iter()
                    .flatten()
                    .filter(|h| h.line == line && h.column < left)
                {
                    if let Some(text) = row.text().get(hit.bytes.clone()) {
                        queue!(
                            out,
                            MoveTo(start + clock + hit.column as u16, row_y),
                            SetAttribute(Attribute::Reverse),
                            Print(text),
                            SetAttribute(Attribute::Reset)
                        )?;
                    }
                }
            }
        }
        Ok(())
    }
}
