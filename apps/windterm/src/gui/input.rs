use super::*;
use egui::{Event, ImeEvent, Key, Modifiers, PointerButton};
use windterm_terminal::Modes;

fn flags(m: Modifiers) -> u8 {
    u8::from(m.shift) + 2 * u8::from(m.alt) + 4 * u8::from(m.ctrl)
}
pub(super) fn button(b: PointerButton) -> u8 {
    match b {
        PointerButton::Primary => 0,
        PointerButton::Middle => 1,
        PointerButton::Secondary => 2,
        _ => 3,
    }
}
pub(super) fn mouse(
    code: u8,
    up: bool,
    x: usize,
    y: usize,
    sgr: bool,
    m: Modifiers,
) -> Option<Vec<u8>> {
    let code = if up && !sgr { 3 } else { code } + 4 * flags(m);
    if sgr {
        Some(
            format!(
                "\x1b[<{code};{};{}{}",
                x + 1,
                y + 1,
                if up { 'm' } else { 'M' }
            )
            .into_bytes(),
        )
    } else if x < 223 && y < 223 {
        Some(vec![27, 91, 77, 32 + code, 33 + x as u8, 33 + y as u8])
    } else {
        None
    }
}
fn key(k: Key, m: Modifiers, modes: Modes, telnet: bool) -> Option<Vec<u8>> {
    use Key::*;
    let f = flags(m);
    Some(match k {
        Enter if telnet || modes.newline => b"\r\n".to_vec(),
        Enter => vec![13],
        Backspace => vec![127],
        Escape => vec![27],
        Tab if m.shift => b"\x1b[Z".to_vec(),
        Tab => vec![9],
        ArrowUp | ArrowDown | ArrowLeft | ArrowRight | Home | End | F1 | F2 | F3 | F4 => {
            let suffix = match k {
                ArrowUp => 'A',
                ArrowDown => 'B',
                ArrowRight => 'C',
                ArrowLeft => 'D',
                Home => 'H',
                End => 'F',
                F1 => 'P',
                F2 => 'Q',
                F3 => 'R',
                _ => 'S',
            };
            if f != 0 {
                format!("\x1b[1;{}{suffix}", 1 + f).into_bytes()
            } else {
                let ss3 = modes.application_cursor || matches!(k, F1 | F2 | F3 | F4);
                vec![27, if ss3 { b'O' } else { b'[' }, suffix as u8]
            }
        }
        Insert | Delete | PageUp | PageDown | F5 | F6 | F7 | F8 | F9 | F10 | F11 | F12 => {
            let n = match k {
                Insert => 2,
                Delete => 3,
                PageUp => 5,
                PageDown => 6,
                _ => [15, 17, 18, 19, 20, 21, 23, 24][k as usize - F5 as usize],
            };
            if f == 0 {
                format!("\x1b[{n}~")
            } else {
                format!("\x1b[{n};{}~", 1 + f)
            }
            .into_bytes()
        }
        _ if m.ctrl && !m.alt => {
            vec![match k {
                Space | Num2 => 0,
                OpenBracket | Num3 => 27,
                Backslash | Num4 => 28,
                CloseBracket | Num5 => 29,
                Num6 => 30,
                Minus | Num7 => 31,
                Questionmark | Num8 => 127,
                _ if k.name().len() == 1 => k.name().as_bytes()[0] & 31,
                _ => return None,
            }]
        }
        _ => return None,
    })
}

fn paste(text: &str, bracketed: bool) -> Vec<u8> {
    let mut data = Vec::new();
    if bracketed {
        data.extend(b"\x1b[200~");
    }
    data.extend(text.bytes().filter(|&b| b != 27 && b != 0));
    if bracketed {
        data.extend(b"\x1b[201~");
    }
    data
}

impl Desk {
    pub(super) fn copy(&self, id: Id) -> bool {
        if let Some(text) = self
            .term(id)
            .and_then(|t| terminal::selection(t.screen(), self.tabs[&id].screen.selection))
        {
            self.ctx.copy_text(text);
            true
        } else {
            false
        }
    }
    pub(super) fn preview(&mut self, targets: Vec<Id>, text: String, pasting: bool) {
        if text.len() > MAX_SEND {
            self.note = "Input exceeds 1 MiB".into();
            return;
        }
        let targets: Vec<_> = targets
            .into_iter()
            .filter_map(|id| {
                let t = self.tabs.get(&id)?;
                (t.status == Status::Running).then_some((id, t.generation))
            })
            .collect();
        if targets.is_empty() {
            self.note = "No connected targets".into();
            return;
        }
        self.dialog = Some(Dialog::Send(targets, text, pasting));
    }
    pub(super) fn deliver(&mut self, targets: &[(Id, u64)], text: &str, pasting: bool) {
        if text.len() > MAX_SEND
            || targets.iter().any(|&(id, generation)| {
                self.tabs
                    .get(&id)
                    .is_none_or(|t| t.generation != generation || t.status != Status::Running)
            })
        {
            self.note = "Targets changed or input too large · Cancelled".into();
            return;
        }
        for &(id, _) in targets {
            let bytes = if pasting {
                paste(text, self.term(id).unwrap().modes().bracketed_paste)
            } else {
                text.as_bytes().to_vec()
            };
            self.send_to(id, bytes);
        }
    }
    // egui uses Tab for focus traversal before widgets run. Reserve it
    // for the terminal unless a native editor, menu or modal owns input.
    pub(super) fn reserve_tabs(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        self.tab_events.clear();
        if self.locked
            || self.dialog.is_some()
            || ctx.wants_keyboard_input()
            || ctx.memory(|m| m.any_popup_open())
            || self.active().is_none_or(|id| self.tabs[&id].local)
        {
            return;
        }
        let mut index = 0;
        input.events.retain(|e| {
            let reserve = matches!(e, Event::Key { key: Key::Tab, .. });
            if reserve {
                self.tab_events.push((index, e.clone()));
            }
            index += 1;
            !reserve
        });
    }
    pub(super) fn keyboard(&mut self, ctx: &egui::Context) {
        if self.dialog.is_some()
            || self.locked
            || ctx.wants_keyboard_input()
            || ctx.memory(|m| m.any_popup_open())
        {
            return;
        }
        let mut events = ctx.input(|i| i.events.clone());
        for (index, event) in self.tab_events.drain(..) {
            events.insert(index.min(events.len()), event);
        }
        let mut committed = None;
        for event in events {
            if self.dialog.is_some() || self.locked {
                break;
            }
            let active = self.active();
            let composing = active.is_some_and(|id| !self.tabs[&id].screen.preedit.is_empty());
            if let Event::Key {
                key,
                pressed: true,
                modifiers,
                repeat,
                ..
            } = event
            {
                if composing {
                    continue;
                }
                if !repeat && self.shortcut(key, modifiers) {
                    break;
                }
            }
            let Some(id) = active else { continue };
            if self.tabs[&id].local || self.tabs[&id].link.is_none() {
                continue;
            }
            let modes = self.term(id).map(|t| t.modes()).unwrap_or_default();
            let bytes = match event {
                Event::Ime(ImeEvent::Preedit(text)) => {
                    self.tabs.get_mut(&id).unwrap().screen.preedit = text;
                    continue;
                }
                Event::Ime(ImeEvent::Commit(text)) => {
                    self.tabs.get_mut(&id).unwrap().screen.preedit.clear();
                    committed = Some(text.clone());
                    text.into_bytes()
                }
                Event::Ime(ImeEvent::Disabled) | Event::WindowFocused(false) => {
                    self.tabs.get_mut(&id).unwrap().screen.preedit.clear();
                    continue;
                }
                _ if composing => continue,
                Event::Copy if !self.copy(id) => vec![3],
                Event::Cut => vec![24],
                Event::Paste(text) => {
                    let targets = self.targets(id);
                    if text.contains(['\r', '\n', '\t', '\x1b'])
                        || targets.len() > 1
                        || text.len() > MAX_SEND
                    {
                        self.preview(targets, text, true);
                        break;
                    }
                    paste(&text, modes.bracketed_paste)
                }
                Event::Text(text) => {
                    if committed.take().as_ref() == Some(&text) {
                        continue;
                    }
                    let mut bytes = Vec::new();
                    if ctx.input(|i| i.modifiers.alt && !i.modifiers.ctrl)
                        && !cfg!(target_os = "macos")
                    {
                        bytes.push(27);
                    }
                    bytes.extend(text.bytes().filter(|b| *b >= 32 && *b != 127));
                    bytes
                }
                Event::Key {
                    key: k,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    if modifiers.shift && matches!(k, Key::PageUp | Key::PageDown) {
                        let t = self.tabs.get_mut(&id).unwrap();
                        if let Some(term) = self.sessions.get(t.sid).unwrap().terminal() {
                            let h = term.screen().rows().len();
                            t.view.scroll(
                                term.screen(),
                                h as isize * if k == Key::PageUp { -1 } else { 1 },
                                h,
                            );
                        }
                        continue;
                    }
                    let telnet = self.tabs[&id].profile.protocol == Protocol::Telnet;
                    let Some(bytes) = key(k, modifiers, modes, telnet) else {
                        continue;
                    };
                    bytes
                }
                _ => continue,
            };
            self.hidden_pointer = self.config.workbench().hide_pointer;
            self.input(id, bytes);
        }
    }
    fn shortcut(&mut self, key: Key, m: Modifiers) -> bool {
        use Key::*;
        if m.command && !m.alt {
            match (key, m.shift) {
                (T, true) => self.local(),
                (N, true) => self.new_profile(),
                (W, true) => self.action(Action::CloseTab),
                (P, true) => self.action(Action::Palette),
                (C, true) => {
                    if let Some(id) = self.active() {
                        self.copy(id);
                    }
                }
                (V, true) => self
                    .ctx
                    .send_viewport_cmd(egui::ViewportCommand::RequestPaste),
                (F, true) => self.action(Action::Search),
                (G, true) => self.action(Action::SearchAll),
                (D, true) => self.action(Action::Split),
                (E, true) => self.action(Action::SplitHorizontal),
                (S, true) => self.save_layout(),
                (Tab, _) => self.action(Action::NextTab),
                (Comma, false) => self.preferences(),
                _ => return false,
            }
        } else if key == Enter && m.shift {
            self.action(Action::LocalInput);
        } else if m.is_none() && (F1..=F12).contains(&key) {
            let Some(&action) = self
                .config
                .workbench()
                .quick_bar
                .get(key as usize - F1 as usize)
            else {
                return false;
            };
            self.action(action);
        } else {
            return false;
        }
        true
    }

    pub(super) fn action(&mut self, action: Action) {
        use Action::*;
        let active = self.active();
        match action {
            Palette => self.dialog = Some(Dialog::Palette(String::new(), 0)),
            Lock => {
                self.locked = true;
                self.broadcast = false;
                self.hidden_pointer = false;
                self.dragging = None;
            }
            Files => {
                self.groups.docks.files = !self.groups.docks.files;
                self.focus = false;
            }
            Sessions => {
                self.groups.docks.right = !self.groups.docks.right;
                self.focus = false;
            }
            Outline => {
                self.groups.docks.right = true;
                self.focus = false;
                self.groups.docks.outline_fraction = 0.35;
            }
            Focus => {
                self.focus = !self.focus;
                self.shell_focus = false;
            }
            Tabs | Shell | Sender => self.show_bottom(match action {
                Shell => Bottom::Shell,
                Tabs => Bottom::Open,
                _ => Bottom::Sender,
            }),
            Theme | Language => {
                let mut settings = self.config.workbench().clone();
                if action == Theme {
                    settings.light_ui = !settings.light_ui
                } else {
                    settings.language = if self.zh() { "en" } else { "zh" }.into();
                }
                if let Ok(cfg) = self.config.revised(
                    settings,
                    self.config.sessions().to_vec(),
                    self.config.auto_log(),
                ) {
                    if let Err(e) = self.apply(cfg) {
                        self.note = e;
                    }
                }
            }
            Sync => self.dialog = Some(Dialog::Sync(self.sync.clone())),
            Search | SearchAll => {
                self.search.open = true;
                self.search.all = action == SearchAll;
                self.search.focus = true;
            }
            NextPane | NextTab => {
                let ids: Vec<_> = if action == NextPane {
                    self.groups
                        .nodes()
                        .iter()
                        .filter_map(|n| {
                            if let GroupNode::Group { selected, .. } = n {
                                Some(*selected)
                            } else {
                                None
                            }
                        })
                        .collect()
                } else {
                    self.groups.ids().collect()
                };
                if !ids.is_empty() {
                    let pos = ids
                        .iter()
                        .position(|&t| Some(t) == active)
                        .map_or(0, |i| i + 1);
                    self.select(ids[pos % ids.len()]);
                }
            }
            _ => {
                let Some(id) = active else { return };
                match action {
                    CloseTab => self.close_request(vec![id]),
                    CloseRight => {
                        let ids = self
                            .groups
                            .peers(id)
                            .iter()
                            .copied()
                            .skip_while(|&t| t != id)
                            .skip(1)
                            .collect();
                        self.close_request(ids);
                    }
                    Split | SplitHorizontal if id != SHELL => self.split(
                        id,
                        if action == Split {
                            Placement::Right
                        } else {
                            Placement::Below
                        },
                    ),
                    TabColor => {
                        self.dialog = Some(Dialog::Rename(
                            id,
                            self.title(id).to_owned(),
                            self.groups.info(id).and_then(|t| t.color),
                        ))
                    }
                    Reconnect => self.connect(id),
                    Log => self.toggle_log(id),
                    WebSearch => {
                        if let Some(text) = self.term(id).and_then(|term| {
                            terminal::selection(term.screen(), self.tabs[&id].screen.selection)
                        }) {
                            self.dialog = Some(Dialog::Web(text, 0));
                        } else {
                            self.note = "Select text first".into();
                        }
                    }
                    _ => {
                        let t = self.tabs.get_mut(&id).unwrap();
                        match action {
                            Follow => t.view.follow(),
                            Timestamps => t.view.timestamps = !t.view.timestamps,
                            LocalInput => {
                                t.local = !t.local;
                                t.focus_line = t.local;
                                t.completion = None;
                                self.ctx.memory_mut(|m| m.stop_text_input());
                            }
                            Fold | Pair => {
                                if let Some(term) = self.sessions.get(t.sid).unwrap().terminal() {
                                    if action == Pair {
                                        t.screen.pair = windterm_workbench::matching_pair(
                                            term.screen(),
                                            &self.config.workbench().delimiters,
                                        );
                                    } else if let Some(section) =
                                        t.view.focused_section(term.screen())
                                    {
                                        t.view.toggle_fold(section);
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        self.ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protocol_modes_and_altgr() {
        let mut modes = Modes::default();
        assert_eq!(
            key(Key::ArrowUp, Modifiers::NONE, modes, false).unwrap(),
            b"\x1b[A"
        );
        modes.application_cursor = true;
        assert_eq!(
            key(Key::ArrowUp, Modifiers::NONE, modes, false).unwrap(),
            b"\x1bOA"
        );
        assert_eq!(key(Key::C, Modifiers::CTRL, modes, false).unwrap(), [3]);
        assert_eq!(
            key(Key::E, Modifiers::CTRL | Modifiers::ALT, modes, false),
            None
        );
        assert_eq!(
            key(Key::Enter, Modifiers::NONE, modes, true).unwrap(),
            b"\r\n"
        );
        assert_eq!(paste("a\x1b[201~b", true), b"\x1b[200~a[201~b\x1b[201~");
        assert_eq!(
            mouse(2, true, 9, 7, false, Modifiers::NONE).unwrap(),
            [27, 91, 77, 35, 42, 40]
        );
        assert_eq!(
            mouse(2, true, 500, 7, true, Modifiers::NONE).unwrap(),
            b"\x1b[<2;501;8m"
        );
    }
}
