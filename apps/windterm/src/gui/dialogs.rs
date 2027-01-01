use super::*;
use controls::{ACTIONS, action_label, lang, tool};
use egui::{ComboBox, Key, ScrollArea, TextEdit};
use windterm_config::{ConnectionSpec, QuickCommand};
use windterm_workbench::{FileEdit, QuickConnectRequest, SearchHit};

#[derive(Default)]
pub(super) struct Search {
    pub open: bool,
    pub all: bool,
    pub focus: bool,
    query: String,
    results: Vec<(Id, u64, SearchHit, String)>,
    index: usize,
    jumped: bool,
}
pub(super) struct Preferences {
    page: usize,
    settings: WorkbenchSettings,
    log: bool,
    theme: String,
}
pub(super) enum Dialog {
    Profile(Option<usize>, Box<SessionProfile>),
    Preferences(Box<Preferences>),
    Rename(Id, String, Option<[u8; 3]>),
    Palette(String, usize),
    Send(Vec<(Id, u64)>, String, bool),
    Web(String, usize),
    Sync(BTreeSet<Id>),
    Close(Vec<Id>),
    File(Id, FileEdit, String),
    Transfer(Id),
    Import(Id, Vec<PathBuf>),
    About,
}

fn profile_fields(ui: &mut Ui, p: &mut SessionProfile, cfg: &Config, zh: bool) {
    ui.horizontal(|ui| {
        ui.label(lang(zh, "Name", "名称"));
        ui.text_edit_singleline(&mut p.name);
    });
    ui.horizontal(|ui| {
        ui.label(lang(zh, "Group", "分组"));
        ui.text_edit_singleline(&mut p.group);
    });
    let old = p.protocol;
    ComboBox::from_label(lang(zh, "Protocol", "协议"))
        .selected_text(format!("{old:?}"))
        .show_ui(ui, |ui| {
            use Protocol::*;
            for protocol in [Shell, Ssh, Serial, Tcp, Telnet, Sftp, Tmux, Custom] {
                ui.selectable_value(&mut p.protocol, protocol, format!("{protocol:?}"));
            }
        });
    if old != p.protocol {
        p.connection = None;
    }
    let spec = p.connection.get_or_insert_with(Default::default);
    use Protocol::*;
    match p.protocol {
        Shell | Custom => {
            let mut program = spec.program.clone().unwrap_or_default();
            ui.label(lang(
                zh,
                "Program · empty for system shell",
                "程序 · 留空使用系统 Shell",
            ));
            if ui.text_edit_singleline(&mut program).changed() {
                spec.program = (!program.is_empty()).then_some(program);
            }
            ui.label(lang(zh, "Arguments · one per line", "参数 · 每行一个"));
            let mut args = spec.args.join("\n");
            if ui
                .add(TextEdit::multiline(&mut args).desired_rows(3))
                .changed()
            {
                spec.args = if args.is_empty() {
                    Vec::new()
                } else {
                    args.split('\n').map(str::to_owned).collect()
                };
            }
        }
        Serial => {
            ui.label(lang(zh, "Device", "设备"));
            ui.text_edit_singleline(spec.device.get_or_insert_with(String::new));
            ui.add(
                egui::DragValue::new(spec.baud_rate.get_or_insert(115200))
                    .range(1..=4_000_000)
                    .suffix(" baud"),
            );
        }
        Tmux => {
            ui.label(lang(zh, "tmux session", "tmux 会话"));
            ui.text_edit_singleline(spec.tmux_session.get_or_insert_with(String::new));
        }
        _ => {
            ui.label(lang(zh, "Host", "主机"));
            ui.text_edit_singleline(spec.host.get_or_insert_with(String::new));
            let mut port = spec.port.unwrap_or(0);
            ui.horizontal(|ui| {
                ui.label(lang(zh, "Port · 0 for default", "端口 · 0 为默认值"));
                if ui.add(egui::DragValue::new(&mut port)).changed() {
                    spec.port = (port != 0).then_some(port);
                }
            });
        }
    }
    ComboBox::from_label(lang(zh, "Terminal palette", "终端配色"))
        .selected_text(p.theme.as_deref().unwrap_or("Default"))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut p.theme, None, "Default");
            for (name, _) in cfg.themes() {
                ui.selectable_value(&mut p.theme, Some(name.into()), name);
            }
        });
    ui.checkbox(&mut p.startup, lang(zh, "Connect on startup", "启动时连接"));
}

impl Preferences {
    fn fields(&mut self, ui: &mut Ui, cfg: &Config, zh: bool) {
        ui.horizontal_wrapped(|ui| {
            for (i, (en, cn)) in [
                ("UI", "外观"),
                ("Terminal", "终端"),
                ("Keys", "按键"),
                ("Sessions", "会话"),
                ("Files", "文件"),
                ("Log", "日志"),
                ("Language", "语言"),
                ("Commands", "命令"),
            ]
            .iter()
            .enumerate()
            {
                ui.selectable_value(&mut self.page, i, lang(zh, en, cn));
            }
        });
        ui.separator();
        let s = &mut self.settings;
        match self.page {
            0 => {
                ui.checkbox(&mut s.light_ui, lang(zh, "Light interface", "浅色界面"));
                ui.add(egui::Slider::new(&mut s.ui_size, 10..=24).text(lang(
                    zh,
                    "UI size",
                    "界面字号",
                )));
                ui.add(egui::Slider::new(&mut s.opacity, 20..=100).text(lang(
                    zh,
                    "Opacity",
                    "不透明度",
                )));
                ui.weak(lang(
                    zh,
                    "Transparency depends on window compositing.",
                    "透明度取决于系统窗口合成支持。",
                ));
            }
            1 => {
                ui.add(egui::Slider::new(&mut s.font_size, 9..=40).text(lang(
                    zh,
                    "Font size",
                    "字号",
                )));
                ComboBox::from_label(lang(zh, "Palette", "配色"))
                    .selected_text(&self.theme)
                    .show_ui(ui, |ui| {
                        for (name, _) in cfg.themes() {
                            ui.selectable_value(&mut self.theme, name.to_owned(), name);
                        }
                    });
                ui.checkbox(&mut s.line_numbers, lang(zh, "Line numbers", "行号"));
                ui.checkbox(&mut s.timestamps, lang(zh, "Timestamps", "时间戳"));
                ui.checkbox(
                    &mut s.hide_pointer,
                    lang(zh, "Hide pointer when typing", "输入时隐藏指针"),
                );
                ui.checkbox(
                    &mut s.copy_on_select,
                    lang(zh, "Copy selection automatically", "选中即复制"),
                );
                ui.checkbox(
                    &mut s.right_paste,
                    lang(zh, "Right click paste", "右键粘贴"),
                );
                ui.checkbox(
                    &mut s.middle_paste,
                    lang(zh, "Middle click paste", "中键粘贴"),
                );
                ui.label(lang(zh, "Delimiter pairs", "配对符号"));
                ui.text_edit_singleline(&mut s.delimiters);
            }
            2 => {
                let mut remove = None;
                for i in 0..s.quick_bar.len() {
                    ui.horizontal(|ui| {
                        ui.label(format!("F{}", i + 1));
                        ComboBox::from_id_salt(("binding", i))
                            .selected_text(action_label(s.quick_bar[i], zh))
                            .show_ui(ui, |ui| {
                                for &(a, en, cn) in ACTIONS {
                                    if ui
                                        .selectable_label(s.quick_bar[i] == a, lang(zh, en, cn))
                                        .clicked()
                                    {
                                        if let Some(pos) = s.quick_bar.iter().position(|&b| b == a)
                                        {
                                            s.quick_bar.swap(i, pos);
                                        } else {
                                            s.quick_bar[i] = a;
                                        }
                                    }
                                }
                            });
                        if ui.small_button("×").clicked() {
                            remove = Some(i);
                        }
                    });
                }
                if let Some(i) = remove {
                    s.quick_bar.remove(i);
                }
                if s.quick_bar.len() < 12 && ui.button("+").clicked() {
                    if let Some((a, _, _)) =
                        ACTIONS.iter().find(|(a, _, _)| !s.quick_bar.contains(a))
                    {
                        s.quick_bar.push(*a);
                    }
                }
            }
            3 => {
                ui.checkbox(
                    &mut s.choose_sessions,
                    lang(zh, "Start on welcome page", "启动时显示欢迎页"),
                );
            }
            4 => {
                ui.label(lang(zh, "Start directory", "起始目录"));
                if let Ok(path) = env::current_dir() {
                    ui.monospace(path.to_string_lossy());
                }
                ui.label(lang(
                    zh,
                    "Choose conflict handling before each transfer.",
                    "传输前可选择重名处理方式。",
                ));
            }
            5 => {
                ui.checkbox(
                    &mut self.log,
                    lang(zh, "Record new sessions automatically", "自动录制新会话"),
                );
                ui.monospace(cfg.log_directory().to_string_lossy());
            }
            6 => {
                ui.selectable_value(&mut s.language, "en".into(), "English");
                ui.selectable_value(&mut s.language, "zh".into(), "简体中文");
            }
            _ => {
                let mut remove = None;
                let mut up = None;
                for (i, q) in s.commands.iter_mut().enumerate() {
                    ui.push_id(i, |ui| {
                        ui.horizontal(|ui| {
                            for (field, hint, width) in [
                                (&mut q.group, "Group", 85.),
                                (&mut q.icon, "Icon", 42.),
                                (&mut q.label, "Label", 130.),
                            ] {
                                ui.add(
                                    TextEdit::singleline(field)
                                        .hint_text(hint)
                                        .desired_width(width),
                                );
                            }
                            if i > 0 && ui.small_button("↑").clicked() {
                                up = Some(i);
                            }
                            if ui.small_button("×").clicked() {
                                remove = Some(i);
                            }
                        });
                        ui.add(TextEdit::multiline(&mut q.text).desired_rows(2));
                    });
                }
                if let Some(i) = up {
                    s.commands.swap(i - 1, i);
                }
                if let Some(i) = remove {
                    s.commands.remove(i);
                }
                if ui.button(lang(zh, "+ Command", "+ 快捷命令")).clicked() {
                    s.commands.push(QuickCommand::default());
                }
            }
        }
    }
}

impl Desk {
    pub(super) fn new_profile(&mut self) {
        let mut p = SessionProfile::local();
        p.name = String::new();
        p.startup = false;
        self.edit_profile(None, p);
    }
    pub(super) fn quick_connect(&mut self, address: &str) {
        let Ok(q) = QuickConnectRequest::parse(address, "Quick Connect") else {
            self.note = "Use ssh, sftp, telnet or tcp followed by a host".into();
            return;
        };
        self.edit_profile(
            None,
            SessionProfile {
                id: None,
                name: q.host().into(),
                startup: false,
                protocol: q.protocol(),
                group: String::new(),
                theme: None,
                connection: Some(ConnectionSpec {
                    host: Some(q.host().into()),
                    port: q.port(),
                    ..Default::default()
                }),
            },
        );
    }
    pub(super) fn edit_profile(&mut self, i: Option<usize>, mut p: SessionProfile) {
        if p.id.is_none() {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            p.id = Some(format!("p{stamp:x}"));
        }
        self.dialog = Some(Dialog::Profile(i, Box::new(p)));
    }
    pub(super) fn preferences(&mut self) {
        self.dialog = Some(Dialog::Preferences(Box::new(Preferences {
            page: 0,
            settings: self.config.workbench().clone(),
            log: self.config.auto_log(),
            theme: self.config.theme_name().into(),
        })));
    }
    pub(super) fn preview_settings(&self) -> &WorkbenchSettings {
        if let Some(Dialog::Preferences(p)) = &self.dialog {
            &p.settings
        } else {
            self.config.workbench()
        }
    }
    pub(super) fn modal(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let zh = self.zh();
        let mut done = false;
        let mut execute = None;
        let response = egui::Modal::new(egui::Id::new("workbench dialog")).show(ctx, |ui| {
            ui.set_width((ctx.screen_rect().width() - 55.).clamp(280., 510.));
            ScrollArea::vertical()
                .max_height((ctx.screen_rect().height() - 90.).max(145.))
                .show(ui, |ui| {
                    self.dialog_content(ui, &mut dialog, &mut done, &mut execute);
                });
            ui.separator();
            if !self.note.is_empty() {
                ui.colored_label(WARN, &self.note);
            }
            if ui.button(lang(zh, "Cancel", "取消")).clicked() {
                done = true;
            }
        });
        if let Some(action) = execute {
            self.action(action);
        } else if !done && !response.should_close() {
            self.dialog = Some(dialog);
        } else {
            ctx.memory_mut(|m| m.stop_text_input());
        }
    }

    fn dialog_content(
        &mut self,
        ui: &mut Ui,
        dialog: &mut Dialog,
        done: &mut bool,
        execute: &mut Option<Action>,
    ) {
        let ctx = &self.ctx.clone();
        let zh = self.zh();
        let first = |ui: &mut Ui, label: &str| {
            ui.heading(label);
            ui.separator();
        };
        match dialog {
            Dialog::About => {
                first(ui, "WindTermRust");
                ui.label(env!("CARGO_PKG_VERSION"));
                ui.label("Ctrl Shift T    Local shell\nCtrl Shift P    Commands\nCtrl Shift F    Search\nCtrl Shift D / E    Split right / below\nShift Enter    Local editor");
            }
            Dialog::Profile(index, p) => {
                first(ui, lang(zh, "Session", "会话"));
                profile_fields(ui, p, &self.config, zh);
                let mut profiles = self.config.sessions().to_vec();
                let old = index.map(|i| profiles[i].reference());
                if let Some(i) = *index {
                    profiles[i] = *p.clone();
                } else {
                    profiles.push(*p.clone());
                }
                let draft = p.endpoint().and_then(|_| {
                    self.config.revised(
                        self.config.workbench().clone(),
                        profiles,
                        self.config.auto_log(),
                    )
                });
                match draft {
                    Ok(cfg) => {
                        let connect = ui.button(lang(zh, "Save and open", "保存并打开")).clicked();
                        if connect || ui.button(lang(zh, "Save", "保存")).clicked() {
                            match self.apply(cfg) {
                                Ok(()) => {
                                    if let Some(old) = old {
                                        self.groups.replace_reference(&old, &p.reference());
                                    }
                                    if connect {
                                        self.open_profile(*p.clone());
                                    }
                                    *done = true;
                                }
                                Err(e) => self.note = e,
                            }
                        }
                    }
                    Err(e) => {
                        ui.colored_label(WARN, e.to_string());
                    }
                }
            }
            Dialog::Preferences(p) => {
                first(ui, lang(zh, "Preferences", "偏好设置"));
                p.fields(ui, &self.config, zh);
                ui.separator();
                if ui.button(lang(zh, "Apply", "应用")).clicked() {
                    let draft = self
                        .config
                        .revised(p.settings.clone(), self.config.sessions().to_vec(), p.log)
                        .and_then(|mut cfg| {
                            cfg.select_theme(&p.theme)?;
                            Ok(cfg)
                        });
                    match draft
                        .map_err(|e| e.to_string())
                        .and_then(|cfg| self.apply(cfg))
                    {
                        Ok(()) => {
                            for t in self.tabs.values_mut() {
                                t.view.timestamps = p.settings.timestamps;
                            }
                            *done = true;
                        }
                        Err(e) => self.note = e,
                    }
                }
                if ui
                    .button(lang(zh, "Restore defaults", "恢复默认值"))
                    .clicked()
                {
                    p.settings = Default::default();
                    p.log = false;
                    p.theme = "night".into();
                }
            }
            Dialog::Rename(id, title, color) => {
                first(ui, lang(zh, "Tab properties", "标签属性"));
                ui.text_edit_singleline(title);
                ui.horizontal(|ui| {
                    for rgb in [
                        [39, 178, 206],
                        [248, 132, 92],
                        [101, 190, 111],
                        [234, 193, 74],
                        [166, 120, 236],
                    ] {
                        if ui
                            .add(
                                egui::Button::new(if *color == Some(rgb) { "✓" } else { "    " })
                                    .fill(Color32::from_rgb(rgb[0], rgb[1], rgb[2])),
                            )
                            .clicked()
                        {
                            *color = Some(rgb);
                        }
                    }
                    if ui.button(lang(zh, "Reset", "清除")).clicked() {
                        *color = None;
                    }
                });
                if ui.button(lang(zh, "Apply", "应用")).clicked()
                    && self.groups.rename(*id, title.clone())
                {
                    self.groups.color(*id, *color);
                    *done = true;
                }
            }
            Dialog::Palette(query, index) => {
                first(ui, lang(zh, "Commands", "命令面板"));
                let edit = ui.add(TextEdit::singleline(query).desired_width(f32::INFINITY));
                edit.request_focus();
                if edit.changed() {
                    *index = 0;
                }
                let matches: Vec<_> = ACTIONS
                    .iter()
                    .filter(|(_, en, cn)| {
                        en.to_lowercase().contains(&query.to_lowercase())
                            || cn.contains(query.as_str())
                    })
                    .collect();
                if !matches.is_empty() {
                    if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
                        *index = (*index + 1) % matches.len();
                    }
                    if ui.input(|i| i.key_pressed(Key::ArrowUp)) {
                        *index = (*index + matches.len() - 1) % matches.len();
                    }
                    *index = (*index).min(matches.len() - 1);
                    if ui.input(|i| i.key_pressed(Key::Enter)) {
                        *execute = Some(matches[*index].0);
                    }
                    for (i, &&(a, en, cn)) in matches
                        .iter()
                        .enumerate()
                        .skip(index.saturating_sub(7))
                        .take(10)
                    {
                        if ui.selectable_label(*index == i, lang(zh, en, cn)).clicked() {
                            *execute = Some(a);
                        }
                    }
                } else {
                    ui.weak(lang(zh, "No results", "无结果"));
                }
            }
            Dialog::Send(targets, text, pasting) => {
                first(
                    ui,
                    if *pasting {
                        lang(zh, "Paste preview", "粘贴预览")
                    } else {
                        lang(zh, "Send preview", "发送预览")
                    },
                );
                for &(id, _) in targets.iter() {
                    ui.label(format!("→ {} #{id}", self.title(id)));
                }
                ui.add(
                    TextEdit::multiline(text)
                        .desired_width(f32::INFINITY)
                        .desired_rows(5)
                        .char_limit(MAX_SEND),
                );
                ui.label(format!(
                    "{} bytes  ·  CR ×{}  LF ×{}  TAB ×{}",
                    text.len(),
                    text.matches('\r').count(),
                    text.matches('\n').count(),
                    text.matches('\t').count()
                ));
                if ui
                    .add_enabled(
                        !text.is_empty() && text.len() <= MAX_SEND,
                        egui::Button::new(lang(zh, "Send", "发送")),
                    )
                    .clicked()
                {
                    self.deliver(targets, text, *pasting);
                    *done = true;
                }
            }
            Dialog::Sync(ids) => {
                first(ui, lang(zh, "Synchronize keystrokes", "同步键盘输入"));
                ids.retain(|id| {
                    self.tabs
                        .get(id)
                        .is_some_and(|t| t.status == Status::Running)
                });
                for id in self
                    .groups
                    .ids()
                    .filter(|id| self.tabs[id].status == Status::Running)
                {
                    let mut on = ids.contains(&id);
                    if ui
                        .checkbox(&mut on, format!("{} #{id}", self.title(id)))
                        .changed()
                    {
                        if on {
                            ids.insert(id);
                        } else {
                            ids.remove(&id);
                        }
                    }
                }
                if ui
                    .add_enabled(
                        ids.len() >= 2,
                        egui::Button::new(lang(zh, "Start broadcast", "开始同步")),
                    )
                    .clicked()
                {
                    self.sync = ids.clone();
                    self.broadcast = true;
                    *done = true;
                }
                if ui.button(lang(zh, "Stop broadcast", "停止同步")).clicked() {
                    self.sync.clear();
                    self.broadcast = false;
                    *done = true;
                }
            }
            Dialog::Web(text, provider) => {
                first(ui, lang(zh, "Open browser", "打开浏览器"));
                ui.text_edit_multiline(text);
                ComboBox::from_id_salt("provider")
                    .selected_text("Search engine")
                    .show_ui(ui, |ui| {
                        for (i, name) in [
                            "Google",
                            "Bing",
                            "GitHub",
                            "Stack Overflow",
                            "Wikipedia",
                            "DuckDuckGo",
                        ]
                        .iter()
                        .enumerate()
                        {
                            ui.selectable_value(provider, i, *name);
                        }
                    });
                if let Some(url) = windterm_workbench::search_url(*provider, text) {
                    ui.label(&url);
                    if ui.button(lang(zh, "Open URL", "打开网址")).clicked() {
                        ctx.open_url(egui::OpenUrl::new_tab(url));
                        *done = true;
                    }
                }
            }
            Dialog::Close(ids) => {
                first(
                    ui,
                    lang(
                        zh,
                        "Cancel active tasks and close?",
                        "取消运行中的任务并关闭？",
                    ),
                );
                if ui.button(lang(zh, "Close tabs", "关闭标签")).clicked() {
                    for &id in ids.iter() {
                        self.close(id);
                    }
                    *done = true;
                }
            }
            Dialog::File(id, op, name) => {
                first(ui, &format!("{op:?}"));
                if *op == FileEdit::Delete {
                    ui.label(name.as_str());
                } else {
                    ui.text_edit_singleline(name);
                }
                if ui.button(lang(zh, "Confirm", "确认")).clicked() {
                    if let Some(t) = self.tabs.get_mut(id) {
                        t.files.edit(ctx, *op, name.clone());
                    }
                    *done = true;
                }
            }
            Dialog::Import(id, paths) => {
                first(ui, lang(zh, "Copy into this folder?", "复制到当前目录？"));
                for path in paths.iter() {
                    if let Some(name) = path.file_name() {
                        ui.label(name.to_string_lossy());
                    }
                }
                ui.label(lang(
                    zh,
                    "Existing files will not be overwritten.",
                    "已有文件不会被覆盖。",
                ));
                if ui.button(lang(zh, "Copy", "复制")).clicked() {
                    if let Some(t) = self.tabs.get_mut(id) {
                        t.files.import(ctx, std::mem::take(paths));
                    }
                    *done = true;
                }
            }
            Dialog::Transfer(id) => {
                first(ui, lang(zh, "Transfer", "传输"));
                let ready = self.transfer_options(ui, *id);
                if ui
                    .add_enabled(ready, egui::Button::new(lang(zh, "Start", "开始")))
                    .clicked()
                {
                    self.tabs.get_mut(id).unwrap().files.transfer(ctx);
                    self.show_bottom(Bottom::Transfers);
                    *done = true;
                }
            }
        }
    }

    pub(super) fn search_bar(&mut self, ui: &mut Ui) {
        let zh = self.zh();
        let edit = ui.add(
            TextEdit::singleline(&mut self.search.query)
                .hint_text(lang(zh, "Find…", "查找…"))
                .desired_width((ui.available_width() - 252.).clamp(80., 345.)),
        );
        let refresh = self.search.focus;
        if refresh {
            edit.request_focus();
            self.search.focus = false;
        }
        let changed = ui
            .checkbox(&mut self.search.all, lang(zh, "All tabs", "所有标签"))
            .changed();
        let next =
            tool(ui, "↓", "Next") || (edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)));
        let prev = tool(ui, "↑", "Previous");
        if refresh || changed || edit.changed() {
            let mut results = Vec::new();
            for id in self
                .groups
                .ids()
                .filter(|&id| self.search.all || Some(id) == self.groups.active())
            {
                let Some(term) = self.term(id) else { continue };
                for hit in windterm_workbench::search(
                    term.screen(),
                    &self.search.query,
                    200 - results.len(),
                ) {
                    let preview = term
                        .screen()
                        .line(hit.line)
                        .unwrap()
                        .text()
                        .chars()
                        .take(90)
                        .collect();
                    results.push((id, self.tabs[&id].generation, hit, preview));
                }
            }
            self.search.results = results;
            self.search.index = 0;
            self.search.jumped = false;
        }
        let count = self.search.results.len();
        let mut jump = next || prev;
        if count > 0 {
            if next && self.search.jumped {
                self.search.index = (self.search.index + 1) % count;
            }
            if prev {
                self.search.index = (self.search.index + count - 1) % count;
            }
            ui.menu_button(format!("{}/{}", self.search.index + 1, count), |ui| {
                ScrollArea::vertical().max_height(240.).show(ui, |ui| {
                    for (i, (id, _, hit, text)) in self.search.results.iter().enumerate() {
                        if ui
                            .button(format!("#{id}   {}    {text}", hit.line + 1))
                            .clicked()
                        {
                            self.search.index = i;
                            jump = true;
                            ui.close_menu();
                        }
                    }
                });
            });
            if jump {
                let (id, generation, hit, _) = self.search.results[self.search.index].clone();
                if let Some(t) = self
                    .tabs
                    .get_mut(&id)
                    .filter(|t| t.generation == generation)
                {
                    if let Some(term) = self.sessions.get(t.sid).unwrap().terminal() {
                        if t.view.jump_hit(term.screen(), &self.search.query, hit) {
                            self.select(id);
                        } else {
                            self.note = "Match expired".into();
                        }
                    }
                }
                self.search.jumped = true;
                edit.request_focus();
            }
        } else {
            ui.weak("0");
        }
        if tool(ui, "×", "Close") || ui.input(|i| i.key_pressed(Key::Escape)) {
            self.search.open = false;
            edit.surrender_focus();
        }
    }
}
