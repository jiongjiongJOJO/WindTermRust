use super::*;
use crossterm::event::MouseEvent;
use std::process::{Command, Stdio};
use windterm_protocol::Endpoint;
use windterm_workbench::search_url;

#[derive(Clone, Copy)]
pub(super) struct Selection {
    pub id: SessionId,
    pub anchor: (u64, usize),
    pub end: (u64, usize),
}

impl Selection {
    pub fn columns(&self, line: u64, width: usize) -> Option<std::ops::Range<usize>> {
        let (first, last) = (self.anchor.min(self.end), self.anchor.max(self.end));
        if !(first.0..=last.0).contains(&line) {
            return None;
        }
        let start = if first.0 == line { first.1 } else { 0 };
        let end = if last.0 == line { last.1 + 1 } else { width };
        Some(start.min(width)..end.min(width))
    }
}

impl Desktop<'_> {
    pub(super) fn start_tab(&mut self, id: SessionId) -> Result<(), Box<dyn Error>> {
        let name = self.sessions.get(id)?.name();
        let profile = self
            .config
            .sessions()
            .iter()
            .find(|p| p.name == name)
            .ok_or("unknown session")?;
        if !profile
            .endpoint()
            .is_ok_and(|ep| self.sessions.connect(id, &ep).is_ok())
        {
            self.sessions.start(id)?;
        }
        if self.config.auto_log() && self.sessions.get(id)?.is_connected() {
            let _ = self.sessions.start_logging(
                id,
                &self.config.log_directory(),
                self.config.log_limits(),
            );
        }
        let mut view = View::default();
        view.content.timestamps = self.config.workbench().timestamps;
        self.views.insert(id, view);
        Ok(())
    }

    pub(super) fn activate_session(&mut self, id: SessionId) -> Result<(), Box<dyn Error>> {
        let tab = self
            .layout
            .tabs()
            .find(|t| t.session() == id)
            .map(|t| t.id());
        if let Some(tab) = tab {
            self.layout.activate_tab(tab)?;
        } else {
            self.layout.open_tab(id, self.sessions.get(id)?.name())?;
            self.resize()?;
            self.start_tab(id)?;
        }
        Ok(())
    }

    pub(super) fn close(&mut self, tab: TabId) -> Result<(), Box<dyn Error>> {
        let id = self.session(tab);
        self.layout.close_tab(tab)?;
        if self.sessions.get(id)?.state() == SessionState::Running {
            self.sessions.stop(id)?;
        }
        self.views.remove(&id);
        self.sync.remove(&id);
        self.pending.retain(|(target, _)| *target != id);
        if self.selection.is_some_and(|s| s.id == id) {
            self.selection = None;
            self.selected.clear();
        }
        Ok(())
    }

    pub(super) fn shell_height(&self) -> u16 {
        if self.shell_open && self.size.1 >= 9 {
            self.size.1 / 3
        } else {
            0
        }
    }

    pub(super) fn toggle_shell(&mut self) -> Result<(), Box<dyn Error>> {
        if !self.shell_open {
            let id = if let Some(id) = self.shell {
                id
            } else {
                let name = (1..)
                    .map(|i| format!("Shell panel {i}"))
                    .find(|s| self.sessions.find(s).is_none())
                    .unwrap();
                let id = self.sessions.create(&name, Protocol::Shell)?;
                self.shell = Some(id);
                id
            };
            if !self.sessions.get(id)?.is_connected() {
                if self.sessions.connect(id, &Endpoint::shell()).is_err() {
                    self.notice = Some("Cannot open shell panel");
                    return Ok(());
                }
                self.views.insert(id, View::default());
            }
        }
        self.shell_open = !self.shell_open;
        self.resize()?;
        Ok(())
    }

    pub(super) fn targets(&self) -> Vec<SessionId> {
        let active = self.active();
        if self.sync.contains(&active) {
            self.sync.iter().copied().collect()
        } else {
            vec![active]
        }
    }

    pub(super) fn dispatch(&mut self, key: KeyEvent) -> Result<(), SessionError> {
        let targets = if self.shell_open {
            vec![self.shell.unwrap()]
        } else {
            self.targets()
        };
        for id in targets {
            let s = self.sessions.get(id)?;
            if let Input::Send(bytes) = input::key(
                key,
                s.terminal().unwrap().modes(),
                s.protocol() == Protocol::Telnet,
            ) {
                self.send(id, bytes);
            }
        }
        Ok(())
    }

    pub(super) fn paste(&mut self, text: &str) -> Result<(), SessionError> {
        let targets = if self.shell_open {
            vec![self.shell.unwrap()]
        } else {
            self.targets()
        };
        for id in targets {
            let term = self.sessions.get(id)?.terminal().unwrap();
            self.send(id, input::paste(text, term.modes()));
        }
        Ok(())
    }

    pub(super) fn select_at(&mut self, mouse: MouseEvent, start: bool) {
        for area in self.areas() {
            let id = self.session(area.tab);
            let x = self.sidebar()
                + area.x
                + if self.clock_in_sidebar(area) {
                    0
                } else {
                    self.clock_width(area)
                };
            let y = self.header_height() + area.y + 1;
            let col = usize::from(mouse.column.saturating_sub(x));
            if mouse.column < x || col >= self.text_columns(area) || mouse.row < y {
                continue;
            }
            let height = usize::from(area.height.saturating_sub(1));
            let screen = self.sessions.get(id).unwrap().terminal().unwrap().screen();
            let view = &mut self.views.get_mut(&id).unwrap().content;
            let visible = view.visible(screen, height);
            if let Some(&line) = visible.get(usize::from(mouse.row - y)) {
                let point = (line, col);
                if start {
                    self.selection = Some(Selection {
                        id,
                        anchor: point,
                        end: point,
                    });
                    self.selected.clear();
                } else if let Some(sel) = self.selection.as_mut().filter(|sel| sel.id == id) {
                    sel.end = point;
                    let mut text = String::new();
                    for &line in &visible {
                        if let Some(range) = sel.columns(line, screen.columns()) {
                            if !text.is_empty() {
                                text.push('\n');
                            }
                            for cell in &screen.line(line).unwrap().cells()[range] {
                                text.push_str(cell.visible_text());
                            }
                            text.truncate(text.trim_end_matches(' ').len());
                        }
                    }
                    self.selected = text;
                    if matches!(mouse.kind, MouseEventKind::Up(_))
                        && self.config.workbench().copy_on_select
                    {
                        self.copy_selection();
                    }
                }
                return;
            }
        }
    }

    pub(super) fn copy_selection(&mut self) {
        if !self.selected.is_empty() {
            self.clipboard.clone_from(&self.selected);
            self.copy_pending = true;
            self.notice = Some("Selection copied");
        }
    }

    pub(super) fn search_online(&mut self, index: usize) {
        let Some(url) = search_url(index, &self.selected) else {
            self.notice = Some("Select up to 2048 bytes first");
            return;
        };
        #[cfg(target_os = "windows")]
        let mut cmd = {
            let mut command = Command::new("rundll32");
            command.arg("url.dll,FileProtocolHandler");
            command
        };
        #[cfg(target_os = "macos")]
        let mut cmd = Command::new("open");
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        let mut cmd = Command::new("xdg-open");
        match cmd
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(mut child) => {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
            }
            Err(_) => self.notice = Some("Cannot open browser"),
        }
    }
}
