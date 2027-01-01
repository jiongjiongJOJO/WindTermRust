use super::*;
use controls::{child, divider, lang, tool};
use egui::{Align, Layout, ScrollArea, TextEdit};
use windterm_workbench::outline;

impl Desk {
    pub(super) fn dock(&mut self, ui: &mut Ui, side: usize, mut r: Rect) {
        let zh = self.zh();
        let bg = ui.visuals().panel_fill;
        ui.painter().rect_filled(r, 0., bg);
        let mut header = r;
        header.max.y = header.top() + 28.;
        ui.painter()
            .rect_filled(header, 0., ui.visuals().faint_bg_color);
        let mut bar = child(
            ui,
            ("dock header", side),
            header.shrink2(vec2(6., 0.)),
            true,
        );
        let mut controls = header;
        controls.min.x = header.right() - 52.;
        bar.set_clip_rect(
            Rect::from_min_max(header.min, controls.left_bottom()).intersect(ui.clip_rect()),
        );
        if side == 2 {
            let zh = self.zh();
            for (tab, en, cn) in [
                (Bottom::Sender, "Sender", "发送器"),
                (Bottom::Transfers, "Transfers", "传输"),
                (Bottom::Shell, "Shell", "Shell"),
                (Bottom::Open, "Open sessions", "已打开会话"),
            ] {
                let label = if r.width() < 390. && tab == Bottom::Open {
                    lang(zh, "Open", "已打开")
                } else {
                    lang(zh, en, cn)
                };
                let response = bar.selectable_label(self.bottom == tab, label);
                if response.clicked() {
                    self.show_bottom(tab);
                }
                if self.bottom == tab {
                    bar.painter().hline(
                        response.rect.x_range(),
                        header.bottom() - 1.,
                        (2., ACCENT),
                    );
                }
            }
        } else {
            bar.colored_label(ACCENT, if side == 0 { "▤" } else { "▥" });
            bar.strong(if side == 0 {
                lang(zh, "Filer", "文件  Filer")
            } else {
                lang(zh, "Sessions", "会话  Session")
            });
            if side == 1 && tool(&mut bar, "+", lang(zh, "New session", "新建会话")) {
                self.new_profile();
            }
        }
        let mut buttons = child(ui, ("dock controls", side), controls, true);
        if tool(&mut buttons, "↗", lang(zh, "Float / dock", "浮动 / 停靠")) {
            self.groups.docks.floating[side] = !self.groups.docks.floating[side];
        }
        if tool(&mut buttons, "×", lang(zh, "Hide", "收起")) {
            let d = &mut self.groups.docks;
            match side {
                0 => d.files = false,
                1 => d.right = false,
                _ => d.bottom = false,
            }
        }
        r.min.y = header.bottom() + 2.;
        let mut panel = child(ui, ("panel", side), r.shrink2(vec2(5., 1.)), false);
        match side {
            0 => self.files(&mut panel),
            1 => self.right(&mut panel),
            _ => match self.bottom {
                Bottom::Sender => self.sender(&mut panel),
                Bottom::Transfers => self.transfers(&mut panel),
                Bottom::Open => self.opened(&mut panel),
                Bottom::Shell => {
                    if !self.tabs.contains_key(&SHELL) {
                        self.attach(SHELL, SessionProfile::local(), true);
                    }
                    let mut area = panel.max_rect();
                    if self.tabs[&SHELL].link.is_none() {
                        if panel
                            .button(lang(zh, "Restart shell", "重启 Shell"))
                            .clicked()
                        {
                            self.connect(SHELL);
                        }
                        area = panel.available_rect_before_wrap();
                    }
                    self.viewport(&mut panel, SHELL, area);
                }
            },
        }
    }
    fn right(&mut self, ui: &mut Ui) {
        let zh = self.zh();
        let r = ui.max_rect();
        let mut top = r;
        top.max.y = top.top() + r.height() * self.groups.docks.outline_fraction;
        let mut splitter = r;
        splitter.min.y = top.bottom();
        splitter.max.y = top.bottom() + 4.;
        if let Some(p) = divider(ui, "outline grip", splitter, false) {
            self.groups.docks.outline_fraction = ((p.y - r.top()) / r.height()).clamp(0.18, 0.82);
        }
        let mut tree = child(ui, "sessions", top, false);
        tree.add(
            TextEdit::singleline(&mut self.filter)
                .hint_text(lang(zh, "Filter sessions…", "筛选会话…"))
                .desired_width(f32::INFINITY),
        );
        let filter = self.filter.to_lowercase();
        let mut groups: BTreeMap<String, Vec<(usize, String, Protocol)>> = BTreeMap::new();
        for (i, p) in self.config.sessions().iter().enumerate() {
            let group = if p.group.is_empty() {
                if matches!(
                    p.protocol,
                    Protocol::Shell | Protocol::Custom | Protocol::Tmux
                ) {
                    lang(zh, "Local", "本地")
                } else {
                    lang(zh, "Remote", "远程")
                }
            } else {
                &p.group
            };
            if p.name.to_lowercase().contains(&filter) || group.to_lowercase().contains(&filter) {
                groups
                    .entry(group.to_string())
                    .or_default()
                    .push((i, p.name.clone(), p.protocol));
            }
        }
        ScrollArea::vertical()
            .id_salt("tree")
            .show(&mut tree, |ui| {
                if groups.is_empty() {
                    ui.weak(lang(zh, "No matching sessions", "无匹配会话"));
                }
                for (group, mut profiles) in groups {
                    profiles.sort_by_key(|p| p.1.to_lowercase());
                    egui::CollapsingHeader::new(RichText::new(&group).strong())
                        .default_open(true)
                        .show(ui, |ui| {
                            for (i, name, protocol) in profiles {
                                let profile = &self.config.sessions()[i];
                                let active = self
                                    .groups
                                    .active()
                                    .and_then(|t| self.groups.info(t))
                                    .is_some_and(|t| t.profile == profile.reference());
                                let res = ui
                                    .add(
                                        egui::Button::new(format!("▸  {name}"))
                                            .selected(active)
                                            .frame(active)
                                            .truncate(),
                                    )
                                    .on_hover_text(format!("{protocol:?}"));
                                if res.double_clicked() {
                                    self.open_profile(profile.clone());
                                }
                                res.context_menu(|ui| {
                                    if ui.button(lang(zh, "Open", "打开")).clicked() {
                                        self.open_profile(self.config.sessions()[i].clone());
                                        ui.close_menu();
                                    }
                                    if ui
                                        .button(lang(zh, "Edit / rename", "编辑 / 重命名"))
                                        .clicked()
                                    {
                                        self.edit_profile(
                                            Some(i),
                                            self.config.sessions()[i].clone(),
                                        );
                                        ui.close_menu();
                                    }
                                    if ui.button(lang(zh, "Duplicate", "复制")).clicked() {
                                        let mut p = self.config.sessions()[i].clone();
                                        p.id = None;
                                        p.name.push_str(" (2)");
                                        p.startup = false;
                                        self.edit_profile(None, p);
                                        ui.close_menu();
                                    }
                                });
                            }
                        });
                }
                if ui.button(lang(zh, "+ New session", "+ 新建会话")).clicked() {
                    self.new_profile();
                }
            });
        let mut bottom = r;
        bottom.min.y = splitter.bottom() + 5.;
        let mut out = child(ui, "outline", bottom, false);
        out.horizontal(|ui| {
            ui.colored_label(ACCENT, "≡");
            ui.strong(lang(zh, "Outline", "大纲  Outline"));
            if tool(ui, "↧", lang(zh, "Follow output", "跟随输出")) {
                self.action(Action::Follow);
            }
        });
        let Some(id) = self.groups.active() else {
            out.weak(lang(zh, "No active tab", "无活动标签"));
            return;
        };
        let t = self.tabs.get_mut(&id).unwrap();
        let Some(term) = self.sessions.get(t.sid).unwrap().terminal() else {
            return;
        };
        let screen = term.screen();
        if t.screen.outline_dirty || t.screen.outline_at.is_none() {
            if t.screen
                .outline_at
                .is_none_or(|at| at.elapsed() >= Duration::from_millis(300))
            {
                t.screen.sections = outline(screen);
                t.screen.outline_at = Some(Instant::now());
                t.screen.outline_dirty = false;
            } else {
                out.ctx().request_repaint_after(Duration::from_millis(300));
            }
        }
        if t.screen.sections.is_empty() {
            out.weak(lang(zh, "Waiting for output…", "等待输出…"));
        }
        ScrollArea::vertical().id_salt(("outline", id)).show_rows(
            &mut out,
            21.,
            t.screen.sections.len(),
            |ui, range| {
                for i in range {
                    let section = &t.screen.sections[i];
                    if let Some(row) = screen.line(section.start) {
                        ui.horizontal(|ui| {
                            if section.end - section.start > 1 {
                                let icon = if t.view.folded_lines(section.start) > 0 {
                                    "+"
                                } else {
                                    "−"
                                };
                                if tool(ui, icon, lang(zh, "Fold / expand", "折叠 / 展开")) {
                                    t.view.toggle_fold(section.clone());
                                }
                            } else {
                                ui.add_space(22.);
                            }
                            if ui
                                .add(
                                    egui::Button::new(format!(
                                        "{}  {}",
                                        section.start + 1,
                                        row.text()
                                    ))
                                    .frame(false)
                                    .truncate(),
                                )
                                .clicked()
                            {
                                t.view.jump(screen, section.start);
                                self.shell_focus = false;
                            }
                        });
                    }
                }
            },
        );
    }

    pub(super) fn show_bottom(&mut self, which: Bottom) {
        self.bottom = which;
        self.groups.docks.bottom = true;
        self.focus = false;
        self.shell_focus = which == Bottom::Shell;
        if self.shell_focus && !self.tabs.contains_key(&SHELL) {
            self.attach(SHELL, SessionProfile::local(), true);
        }
        self.ctx.memory_mut(|m| m.stop_text_input());
    }
    fn opened(&mut self, ui: &mut Ui) {
        let zh = self.zh();
        let ids: Vec<_> = self.groups.ids().collect();
        ui.horizontal(|ui| {
            if ui.button(lang(zh, "Sync targets…", "同步目标…")).clicked() {
                self.action(Action::Sync);
            }
            ui.add(
                TextEdit::singleline(&mut self.open_filter)
                    .hint_text(lang(zh, "Find a tab…", "查找标签…"))
                    .desired_width(150.),
            );
            if self.broadcast {
                ui.colored_label(WARN, format!("● SYNC ×{}", self.sync.len()));
            }
        });
        ScrollArea::vertical().show(ui, |ui| {
            for id in ids {
                if !self
                    .title(id)
                    .to_lowercase()
                    .contains(&self.open_filter.to_lowercase())
                {
                    continue;
                }

                let status = self.tabs[&id].status;
                ui.push_id(id, |ui| {
                    ui.horizontal(|ui| {
                        let group = self.groups.group(id).unwrap() + 1;
                        if ui
                            .selectable_label(
                                self.groups.active() == Some(id),
                                format!("[{group}]  {}  #{id}", self.title(id)),
                            )
                            .clicked()
                        {
                            self.select(id);
                        }
                        ui.colored_label(status.color(), status.label());
                        if self.tabs[&id].link.is_some() {
                            if ui.small_button(lang(zh, "Disconnect", "断开")).clicked() {
                                self.disconnect(id);
                            }
                        } else if ui.small_button(lang(zh, "Reconnect", "重连")).clicked() {
                            self.connect(id);
                        }
                        if ui.small_button("×").clicked() {
                            self.close_request(vec![id]);
                        }
                    })
                });
            }
        });
    }
    fn sender(&mut self, ui: &mut Ui) {
        let zh = self.zh();
        let targets = if self.sender_all {
            self.groups
                .ids()
                .filter(|id| self.tabs[id].status == Status::Running)
                .collect::<Vec<_>>()
        } else {
            self.groups
                .active()
                .map(|id| self.targets(id))
                .unwrap_or_default()
        };
        let labels = targets
            .iter()
            .map(|&id| format!("{} #{id}", self.title(id)))
            .collect::<Vec<_>>()
            .join(" · ");
        ui.horizontal(|ui| {
            ui.label(lang(zh, "To", "目标"));
            ui.add_sized(
                [ui.available_width().min(280.) * 0.6, 19.],
                egui::Label::new(&labels).truncate(),
            )
            .on_hover_text(labels);
            ui.checkbox(&mut self.sender_all, lang(zh, "All", "全部"));
            ui.separator();
            egui::ComboBox::from_id_salt("ending")
                .width(62.)
                .selected_text(["None", "CR", "LF", "CRLF"][self.ending])
                .show_ui(ui, |ui| {
                    for (i, label) in ["None", "CR", "LF", "CRLF"].iter().enumerate() {
                        ui.selectable_value(&mut self.ending, i, *label);
                    }
                });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(
                        !targets.is_empty() && !self.sender.is_empty(),
                        egui::Button::new(lang(zh, "Send…", "发送…")),
                    )
                    .clicked()
                {
                    let mut text = self.sender.clone();
                    text.push_str(["", "\r", "\n", "\r\n"][self.ending]);
                    self.preview(targets, text, false);
                }
                if ui.available_width() > 55. && ui.button(lang(zh, "Clear", "清空")).clicked() {
                    self.sender.clear();
                }
            });
        });
        ScrollArea::vertical()
            .id_salt("sender text")
            .show(ui, |ui| {
                ui.add_sized(
                    [ui.available_width(), ui.available_height().max(34.)],
                    TextEdit::multiline(&mut self.sender)
                        .font(egui::TextStyle::Monospace)
                        .hint_text(lang(zh, "Enter text to send…", "输入待发送内容…"))
                        .char_limit(MAX_SEND),
                );
            });
    }
    pub(super) fn quickbar(&mut self, ui: &mut Ui) {
        let zh = self.zh();
        if tool(ui, "⚡", lang(zh, "Edit quick commands", "编辑快捷命令")) {
            self.preferences();
        }
        let commands = &self.config.workbench().commands;
        let mut selected = None;
        let groups: BTreeSet<_> = commands.iter().map(|q| q.group.as_str()).collect();
        if !groups.is_empty() {
            if !groups.contains(self.command_group.as_str()) {
                self.command_group = groups.first().unwrap().to_string();
            }
            egui::ComboBox::from_id_salt("command groups")
                .width(90.)
                .selected_text(&self.command_group)
                .show_ui(ui, |ui| {
                    for group in groups {
                        ui.selectable_value(&mut self.command_group, group.into(), group);
                    }
                });
        } else {
            ui.strong(lang(zh, "Quick commands", "快捷命令"));
        }
        ui.separator();
        ScrollArea::horizontal().show(ui, |ui| {
            if commands.is_empty() {
                for (name, cn, text) in if cfg!(windows) {
                    [
                        ("Files", "文件", "dir"),
                        ("Location", "位置", "cd"),
                        ("System", "系统", "ver"),
                    ]
                } else {
                    [
                        ("Files", "文件", "ls -la"),
                        ("Location", "位置", "pwd"),
                        ("System", "系统", "uname -a"),
                    ]
                } {
                    if ui.button(lang(zh, name, cn)).on_hover_text(text).clicked() {
                        selected = Some(text.to_owned());
                    }
                }
            }
            for q in commands.iter().filter(|q| q.group == self.command_group) {
                if ui
                    .button(format!("{} {}", q.icon, q.label))
                    .on_hover_text(&q.text)
                    .clicked()
                {
                    selected = Some(q.text.clone());
                }
            }
        });
        if let (Some(text), Some(id)) = (selected, self.active()) {
            self.preview(self.targets(id), format!("{text}\r"), false);
        }
    }
    pub(super) fn status(&mut self, ui: &mut Ui) {
        let zh = self.zh();
        let active = self.active();
        if self.broadcast {
            ui.colored_label(WARN, format!("● SYNC ×{}", self.sync.len()));
            if ui.small_button(lang(zh, "Stop", "停止")).clicked() {
                self.broadcast = false;
            }
        }
        if !self.note.is_empty() {
            if ui.small_button("×").clicked() {
                self.note.clear();
            }
            ui.add_sized(
                [ui.available_width().min(340.) * 0.7, 18.],
                egui::Label::new(&self.note).truncate(),
            )
            .on_hover_text(&self.note);
        } else {
            ui.label(lang(zh, "Ready", "就绪"));
        }
        if let Some(id) = active {
            let t = &self.tabs[&id];
            let session = self.sessions.get(t.sid).unwrap();
            ui.separator();
            ui.colored_label(
                t.status.color(),
                format!("●  {:?}  {}", t.profile.protocol, t.status.label()),
            );
            if session.is_logging() {
                ui.colored_label(WARN, "● REC");
            }
            if session.log_failed() {
                ui.colored_label(WARN, "Log error");
            }
            if t.local {
                ui.colored_label(ACCENT, "LOCAL");
            } else {
                ui.label("VT");
            }
            if let Some(term) = session.terminal() {
                let s = term.screen();
                let c = s.cursor();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.monospace(format!("{}:{}   ", c.row + 1, c.column + 1));
                    ui.separator();
                    ui.monospace(format!("{} × {}", s.columns(), s.rows().len()));
                    ui.separator();
                    ui.label("UTF-8");
                    if ui.available_width() > 140. {
                        ui.label(session.options().terminal_type().name());
                    }
                });
            }
        }
    }
    pub(super) fn line_editor(&mut self, ui: &mut Ui, id: Id) {
        use egui::{Key, Modifiers};
        ui.colored_label(ACCENT, "LOCAL");
        let t = self.tabs.get_mut(&id).unwrap();
        let edit_id = ui.make_persistent_id(("editor", id));
        let focused = ui.memory(|m| m.has_focus(edit_id));
        let candidates: Vec<_> = self
            .config
            .workbench()
            .snippets
            .iter()
            .filter(|s| s.starts_with(&t.line))
            .take(8)
            .collect();
        let mut accepted = None;
        if focused {
            ui.input_mut(|i| {
                if !candidates.is_empty() && i.consume_key(Modifiers::NONE, Key::Tab) {
                    t.completion = Some(0);
                }
                if let Some(index) = &mut t.completion {
                    if candidates.is_empty() || i.consume_key(Modifiers::NONE, Key::Escape) {
                        t.completion = None;
                    } else {
                        if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                            *index += 1;
                        }
                        if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                            *index += candidates.len() - 1;
                        }
                        *index %= candidates.len();
                        if i.consume_key(Modifiers::NONE, Key::Enter) {
                            accepted = Some(candidates[*index].clone());
                        }
                    }
                }
            });
        }
        let edit = ui.add(
            TextEdit::singleline(&mut t.line)
                .id(edit_id)
                .desired_width((ui.available_width() - 86.).max(55.)),
        );
        if t.focus_line {
            edit.request_focus();
            t.focus_line = false;
        }
        if edit.changed() {
            t.completion = None;
        }
        if tool(ui, "▾", "Completions") && !candidates.is_empty() {
            t.completion = Some(0);
            edit.request_focus();
        }
        if let Some(index) = t.completion {
            let pos = edit.rect.left_top() - vec2(0., candidates.len() as f32 * 24. + 14.);
            egui::Area::new(edit_id.with("completions"))
                .order(egui::Order::Foreground)
                .fixed_pos(pos)
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        for (i, candidate) in candidates.iter().enumerate() {
                            if ui
                                .selectable_label(index == i, candidate.as_str())
                                .clicked()
                            {
                                accepted = Some((*candidate).clone());
                            }
                        }
                    });
                });
        }
        if let Some(value) = accepted {
            t.line = value;
            t.completion = None;
            edit.request_focus();
            return;
        }
        if edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter) && i.modifiers.shift) {
            t.local = false;
            t.completion = None;
            return;
        }
        if tool(ui, "↵", "Send") || (edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
        {
            let bytes = format!("{}\r", t.line).into_bytes();
            t.line.clear();
            t.completion = None;
            self.input(id, bytes);
            edit.request_focus();
        }
    }
}
