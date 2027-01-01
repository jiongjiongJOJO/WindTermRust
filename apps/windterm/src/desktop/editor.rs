//! Local, non-echoing-to-the-peer command composer. Cursor offsets are always
//! UTF-8 boundaries and navigation/deletion operates on complete graphemes.
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::collections::BTreeSet;
use unicode_segmentation::UnicodeSegmentation;
use windterm_terminal::Screen;

#[derive(Default)]
pub(super) struct Editor {
    text: String,
    cursor: usize,
    normal: bool,
    ending: usize,
    choices: Vec<String>,
    selected: usize,
}

pub(super) enum Edit {
    Continue,
    Close,
    Send(Vec<u8>),
}

impl Editor {
    pub fn status(&self) -> String {
        let mode = if self.normal { "NORMAL" } else { "INSERT" };
        let ending = ["CR", "LF", "CRLF", "none"][self.ending];
        let choice = self.choices.get(self.selected).map_or("", String::as_str);
        format!(
            "{mode} {ending}  {}▏{}  {choice}",
            &self.text[..self.cursor],
            &self.text[self.cursor..]
        )
    }

    fn prev(&self) -> usize {
        self.text[..self.cursor]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(i, _)| i)
    }

    fn next(&self) -> usize {
        self.cursor
            + self.text[self.cursor..]
                .graphemes(true)
                .next()
                .map_or(0, str::len)
    }

    fn prefix(&self) -> &str {
        self.text[..self.cursor]
            .rsplit(char::is_whitespace)
            .next()
            .unwrap_or_default()
    }

    fn insert(&mut self, text: &str) {
        if self.text.len() + text.len() <= 8192 && !text.chars().any(char::is_control) {
            self.text.insert_str(self.cursor, text);
            self.cursor += text.len();
        }
    }

    pub fn paste(&mut self, text: &str) {
        self.choices.clear();
        self.insert(text);
    }

    fn complete(&mut self, screen: &Screen, snippets: &[String]) {
        let prefix = self.prefix();
        let mut words: BTreeSet<String> = snippets
            .iter()
            .filter(|s| s.starts_with(prefix))
            .cloned()
            .collect();
        for line in screen.line_range().rev().take(512) {
            let text = screen.line(line).unwrap().text();
            for word in text.split_whitespace() {
                if word.len() > prefix.len() && word.starts_with(prefix) && word.len() <= 256 {
                    words.insert(word.to_owned());
                }
                if words.len() >= 128 {
                    break;
                }
            }
            if words.len() >= 128 {
                break;
            }
        }
        self.choices = words.into_iter().collect();
        self.selected = 0;
    }

    pub fn key(&mut self, key: KeyEvent, screen: &Screen, snippets: &[String]) -> Edit {
        use KeyCode::*;
        let code = key.code;
        if !self.choices.is_empty() {
            let n = self.choices.len();
            match code {
                Down | Tab => self.selected = (self.selected + 1) % n,
                Up | BackTab => self.selected = (self.selected + n - 1) % n,
                Esc => self.choices.clear(),
                Enter => {
                    let word = self.choices.swap_remove(self.selected);
                    let from = self.cursor - self.prefix().len();
                    self.text.replace_range(from..self.cursor, "");
                    self.cursor = from;
                    self.insert(&word);
                    self.choices.clear();
                }
                _ => {
                    self.choices.clear();
                    return self.key(key, screen, snippets);
                }
            }
            return Edit::Continue;
        }
        match code {
            Char('n') if key.modifiers == KeyModifiers::CONTROL => {
                self.ending = (self.ending + 1) % 4
            }
            Esc if self.normal => return Edit::Close,
            Esc => self.normal = true,
            Char('i') if self.normal => self.normal = false,
            Char('a') if self.normal => {
                self.cursor = self.next();
                self.normal = false;
            }
            Char('h') if self.normal => self.cursor = self.prev(),
            Char('l') if self.normal => self.cursor = self.next(),
            Char('0') if self.normal => self.cursor = 0,
            Char('$') if self.normal => self.cursor = self.text.len(),
            Char('x') if self.normal => {
                self.text.drain(self.cursor..self.next());
            }
            Left => self.cursor = self.prev(),
            Right => self.cursor = self.next(),
            Home => self.cursor = 0,
            End => self.cursor = self.text.len(),
            Delete => {
                self.text.drain(self.cursor..self.next());
            }
            Backspace => {
                let from = self.prev();
                self.text.drain(from..self.cursor);
                self.cursor = from;
            }
            Tab => self.complete(screen, snippets),
            Enter => {
                let mut bytes = std::mem::take(&mut self.text).into_bytes();
                bytes.extend_from_slice(["\r", "\n", "\r\n", ""][self.ending].as_bytes());
                self.cursor = 0;
                return Edit::Send(bytes);
            }
            Char(ch)
                if !self.normal
                    && !key
                        .modifiers
                        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                self.insert(ch.encode_utf8(&mut [0; 4]));
            }
            _ => {}
        }
        Edit::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windterm_terminal::Terminal;

    #[test]
    fn completion_can_be_cancelled_or_accepted_before_sending() {
        let mut term = Terminal::default();
        term.feed(b"branch");
        let snippets = [String::from("build")];
        let mut editor = Editor::default();
        editor.paste("e\u{301}b");
        let key = |editor: &mut Editor, code| {
            editor.key(
                KeyEvent::new(code, KeyModifiers::NONE),
                term.screen(),
                &snippets,
            )
        };
        key(&mut editor, KeyCode::Left);
        key(&mut editor, KeyCode::Backspace);
        key(&mut editor, KeyCode::End);
        key(&mut editor, KeyCode::Tab);
        assert_eq!(editor.choices, ["branch", "build"]);
        key(&mut editor, KeyCode::Esc);
        assert_eq!(editor.text, "b");
        key(&mut editor, KeyCode::Tab);
        key(&mut editor, KeyCode::Down);
        assert!(matches!(key(&mut editor, KeyCode::Enter), Edit::Continue));
        editor.key(
            KeyEvent::new(KeyCode::Char('n'), KeyModifiers::CONTROL),
            term.screen(),
            &snippets,
        );
        let Edit::Send(data) = key(&mut editor, KeyCode::Enter) else {
            panic!("expected a completed command");
        };
        assert_eq!(data, b"build\n");
    }
}
