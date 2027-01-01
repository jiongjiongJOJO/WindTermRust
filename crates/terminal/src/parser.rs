use vte::{Params, Perform};

use crate::{CursorShape, MouseTracking, State};

impl State {
    // Batch printable runs only after VTE has classified the bytes. Flush
    // before any control action, non-ASCII glyph or externally visible frame.
    pub(crate) fn flush_ascii(&mut self) {
        if !self.ascii.is_empty() {
            self.screen.print_ascii(&self.ascii, self.modes);
            self.ascii.clear();
        }
    }

    fn reply(&mut self, bytes: &[u8]) {
        if self.replies.len() + bytes.len() <= 4096 {
            self.replies.extend_from_slice(bytes);
        }
    }

    fn home(&mut self) {
        let row = if self.modes.origin {
            self.screen.margins.start
        } else {
            0
        };
        self.screen.move_to(row, 0);
    }

    fn tab(&mut self, count: usize, forward: bool) {
        let pos = self.screen.cursor;
        let col = if forward {
            (pos.column + 1..self.tabs.len())
                .filter(|&i| self.tabs[i])
                .nth(count - 1)
                .unwrap_or(self.tabs.len() - 1)
        } else {
            (0..pos.column)
                .rev()
                .filter(|&i| self.tabs[i])
                .nth(count - 1)
                .unwrap_or(0)
        };
        self.screen.move_to(pos.row, col);
    }

    fn mode(&mut self, private: bool, code: u16, on: bool) {
        match (private, code) {
            (false, 4) => self.modes.insert = on,
            (false, 20) => self.modes.newline = on,
            (true, 1) => self.modes.application_cursor = on,
            (true, 6) => {
                self.modes.origin = on;
                self.home();
            }
            (true, 7) => {
                self.modes.auto_wrap = on;
                self.screen.at_margin = false;
            }
            (true, 12) => self.modes.cursor_blink = on,
            (true, 25) => self.modes.cursor_visible = on,
            (true, 47 | 1047 | 1049) => self.alternate(on),
            (true, 1048) if on => self.screen.save_cursor(),
            (true, 1048) => self.screen.restore_cursor(),
            (true, 1000 | 1002 | 1003) => {
                self.modes.mouse = match (on, code) {
                    (false, _) => MouseTracking::Off,
                    (_, 1000) => MouseTracking::Press,
                    (_, 1002) => MouseTracking::Drag,
                    _ => MouseTracking::Motion,
                };
            }
            (true, 1006) => self.modes.sgr_mouse = on,
            (true, 2004) => self.modes.bracketed_paste = on,
            _ => {}
        }
    }
}

impl Perform for State {
    fn hook(&mut self, params: &Params, intermediates: &[u8], ignore: bool, action: char) {
        self.decscl_query =
            if !ignore && intermediates == b"$" && action == 'q' && params.iter().eq([&[0][..]]) {
                Some(b"\"p")
            } else {
                None
            };
    }

    fn put(&mut self, byte: u8) {
        self.decscl_query = self
            .decscl_query
            .and_then(|rest| rest.strip_prefix(&[byte]));
    }

    fn print(&mut self, ch: char) {
        self.decscl_query = None;
        if !ch.is_control() {
            let glyph = if self.line_drawing[self.active_charset] {
                dec_graphic(ch)
            } else {
                ch
            };
            if !self.screen.style.hidden {
                if let Some(text) = &mut self.transcript {
                    text.push(glyph);
                }
            }
            if glyph.is_ascii() {
                self.ascii.push(glyph);
                if self.ascii.len() == 4096 {
                    self.flush_ascii();
                }
            } else {
                self.flush_ascii();
                self.screen.print(glyph, self.modes);
            }
        }
    }

    fn execute(&mut self, byte: u8) {
        self.decscl_query = None;
        self.flush_ascii();
        if let Some(text) = &mut self.transcript {
            match byte {
                b'\t' => text.push('\t'),
                0x0a..=0x0c => text.push('\n'),
                _ => {}
            }
        }
        let screen = &mut self.screen;
        match byte {
            0x0e => self.active_charset = 1,
            0x0f => self.active_charset = 0,
            0x08 => screen.relative(0, -1),
            b'\t' => self.tab(1, true),
            0x0a..=0x0c => {
                if self.modes.newline {
                    screen.cursor.column = 0;
                }
                screen.line_feed();
            }
            b'\r' => screen.move_to(screen.cursor.row, 0),
            _ => {}
        }
    }

    fn esc_dispatch(&mut self, intermediates: &[u8], ignore: bool, byte: u8) {
        self.flush_ascii();
        // VTE calls unhook on cancellation too. Wait for the complete ESC \.
        let report_level = matches!(self.decscl_query.take(), Some([]));
        if ignore {
            return;
        }
        match intermediates {
            [slot @ (b'(' | b')')] if matches!(byte, b'B' | b'0') => {
                self.line_drawing[usize::from(*slot == b')')] = byte == b'0';
                return;
            }
            [b'#'] if byte == b'8' => {
                let cols = self.screen.columns();
                let fill = "E".repeat(cols);
                for row in &mut self.screen.rows {
                    row.ascii(0, &fill, self.screen.style);
                }
                self.screen.damage(0..self.screen.rows.len());
                self.home();
                return;
            }
            [] => {}
            _ => return,
        }
        match byte {
            b'\\' if report_level => {
                if let Some(reply) = self.screen.options.kind.conformance_report() {
                    self.reply(reply);
                }
            }
            b'Z' => self.reply(self.screen.options.kind.attributes()),
            b'7' => self.screen.save_cursor(),
            b'8' => self.screen.restore_cursor(),
            b'D' => self.screen.line_feed(),
            b'E' => {
                self.screen.cursor.column = 0;
                self.screen.line_feed();
            }
            b'H' => self.tabs[self.screen.cursor.column] = true,
            b'M' => self.screen.reverse_index(),
            b'c' => {
                let mut reset = Self::new(self.options());
                reset.screen.received = self.screen.received;
                reset.transcript = self.transcript.take();
                *self = reset;
            }
            _ => {}
        }
    }

    fn osc_dispatch(&mut self, params: &[&[u8]], _bell_terminated: bool) {
        self.decscl_query = None;
        // Only titles are interpreted. No clipboard, process or filesystem effects.
        if let [b"0" | b"2", parts @ ..] = params {
            let bytes = parts.join(&b';');
            self.title = String::from_utf8_lossy(&bytes)
                .chars()
                .filter(|ch| !ch.is_control())
                .take(256)
                .collect();
        }
    }

    fn csi_dispatch(&mut self, params: &Params, intermediates: &[u8], ignore: bool, action: char) {
        self.decscl_query = None;
        self.flush_ascii();
        if ignore {
            return;
        }
        if matches!(action, 'h' | 'l') && matches!(intermediates, [] | [b'?']) {
            for group in params {
                self.mode(!intermediates.is_empty(), group[0], action == 'h');
            }
            return;
        }
        if intermediates == b" " && action == 'q' {
            let kind = params.iter().next().map_or(0, |item| item[0]);
            self.modes.cursor_shape = match kind {
                0..=2 => CursorShape::Block,
                3 | 4 => CursorShape::Underline,
                5 | 6 => CursorShape::Bar,
                _ => return,
            };
            self.modes.cursor_blink = matches!(kind, 0 | 1 | 3 | 5);
            return;
        }
        let parameter = params.iter().next().map_or(0, |item| item[0]);
        if action == 'n' && matches!(intermediates, [] | [b'?']) {
            match parameter {
                5 if intermediates.is_empty() => self.reply(b"\x1b[0n"),
                6 => {
                    let cursor = self.screen.cursor;
                    let origin = if self.modes.origin {
                        self.screen.margins.start
                    } else {
                        0
                    };
                    let prefix = if intermediates.is_empty() { "" } else { "?" };
                    let (row, col) = (cursor.row.saturating_sub(origin) + 1, cursor.column + 1);
                    self.reply(format!("\x1b[{prefix}{row};{col}R").as_bytes());
                }
                _ => {}
            }
            return;
        }
        if action == 'c' && parameter == 0 && intermediates.is_empty() {
            self.reply(self.screen.options.kind.attributes());
            return;
        }
        if !intermediates.is_empty() {
            return;
        }
        let mut args = params.iter().map(|group| group[0]);
        let first = args.next().unwrap_or(0);
        let second = usize::from(args.next().unwrap_or(0));
        let count = usize::from(first.max(1));
        let delta = count as isize;
        let screen = &mut self.screen;
        let pos = screen.cursor;
        let cols = screen.columns();
        let rows = screen.rows.len();

        match action {
            'A' => screen.relative(-delta, 0),
            'B' | 'e' => screen.relative(delta, 0),
            'C' | 'a' => screen.relative(0, delta),
            'D' => screen.relative(0, -delta),
            'E' | 'F' => {
                screen.relative(if action == 'E' { delta } else { -delta }, 0);
                screen.cursor.column = 0;
            }
            'G' | '`' => screen.move_to(pos.row, count - 1),
            'H' | 'f' | 'd' => {
                let row = if self.modes.origin {
                    (screen.margins.start + count - 1).min(screen.margins.end - 1)
                } else {
                    count - 1
                };
                let col = if action == 'd' {
                    pos.column
                } else {
                    second.saturating_sub(1)
                };
                screen.move_to(row, col);
            }
            'I' | 'Z' => self.tab(count, action == 'I'),
            'g' if first == 0 => self.tabs[pos.column] = false,
            'g' if first == 3 => self.tabs.fill(false),
            'J' => screen.erase_display(first),
            'K' => screen.erase_line(first),
            'X' | '@' | 'P' => {
                screen.at_margin = false;
                screen.damage(pos.row..pos.row + 1);
                let line = &mut screen.rows[pos.row];
                match action {
                    '@' => line.insert(pos.column, count, screen.style),
                    'P' => line.delete(pos.column, count, screen.style),
                    _ => line.erase(pos.column..(pos.column + count).min(cols), screen.style),
                }
            }
            'L' | 'M' if screen.margins.contains(&pos.row) => {
                let area = pos.row..screen.margins.end;
                if action == 'L' {
                    screen.scroll_down(area, count);
                } else {
                    screen.scroll_up(area, count, false);
                }
                screen.move_to(pos.row, 0);
            }
            'S' => screen.scroll_up(screen.margins.clone(), count, true),
            'T' => screen.scroll_down(screen.margins.clone(), count),
            'm' => {
                screen.style.sgr(params);
                if screen.options.kind.monochrome() {
                    screen.style.foreground = crate::Color::Default;
                    screen.style.background = crate::Color::Default;
                }
            }
            'r' => {
                let bottom = if second == 0 { rows } else { second };
                if count < bottom && bottom <= rows {
                    screen.margins = count - 1..bottom;
                    self.home();
                }
            }
            's' => screen.save_cursor(),
            'u' => screen.restore_cursor(),
            _ => {}
        }
    }
}

// VT special graphics selected in G0 or G1. Preserve unrelated Unicode text.
fn dec_graphic(ch: char) -> char {
    match ch {
        '_' => ' ',
        '`' => '◆',
        'a' => '▒',
        'b' => '␉',
        'c' => '␌',
        'd' => '␍',
        'e' => '␊',
        'f' => '°',
        'g' => '±',
        'h' => '␤',
        'i' => '␋',
        'j' => '┘',
        'k' => '┐',
        'l' => '┌',
        'm' => '└',
        'n' => '┼',
        'o' => '⎺',
        'p' => '⎻',
        'q' => '─',
        'r' => '⎼',
        's' => '⎽',
        't' => '├',
        'u' => '┤',
        'v' => '┴',
        'w' => '┬',
        'x' => '│',
        'y' => '≤',
        'z' => '≥',
        '{' => 'π',
        '|' => '≠',
        '}' => '£',
        '~' => '·',
        _ => ch,
    }
}
