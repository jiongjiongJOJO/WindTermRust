use super::*;
use egui::{Align, Layout, ScrollArea, Stroke, TextEdit, UiBuilder};

pub(super) fn lang<'a>(zh: bool, en: &'a str, cn: &'a str) -> &'a str {
    if zh { cn } else { en }
}
pub(super) const ACTIONS: &[(Action, &str, &str)] = {
    use Action::*;
    &[
        (Search, "Find", "查找"),
        (SearchAll, "Find across tabs", "跨标签查找"),
        (Outline, "Outline", "大纲"),
        (Fold, "Fold section", "折叠段落"),
        (Timestamps, "Timestamps", "时间戳"),
        (Log, "Toggle recording", "切换录制"),
        (Files, "Filer", "文件"),
        (Sessions, "Sessions", "会话"),
        (NextTab, "Next tab", "下一个标签"),
        (NextPane, "Next group", "下一个标签组"),
        (Split, "Split right", "向右分屏"),
        (SplitHorizontal, "Split below", "向下分屏"),
        (CloseTab, "Close tab", "关闭标签"),
        (CloseRight, "Close to the right", "关闭右侧标签"),
        (TabColor, "Rename & color", "重命名和颜色"),
        (Follow, "Follow output", "跟随输出"),
        (Palette, "Command palette", "命令面板"),
        (Tabs, "Open sessions", "已打开会话"),
        (Theme, "Light / dark UI", "深浅界面"),
        (Language, "English / 中文", "中文 / English"),
        (Focus, "Focus mode", "专注模式"),
        (LocalInput, "Local line editor", "本地行编辑"),
        (Sync, "Synchronize input", "同步输入"),
        (Sender, "Sender", "发送器"),
        (Shell, "Shell", "独立 Shell"),
        (Pair, "Match brackets", "匹配括号"),
        (Lock, "Lock screen", "遮屏"),
        (WebSearch, "Search selection online", "外部检索选区"),
        (Reconnect, "Reconnect", "重新连接"),
    ]
};

pub(super) fn action_label(action: Action, zh: bool) -> &'static str {
    ACTIONS
        .iter()
        .find(|(a, _, _)| *a == action)
        .map_or("", |(_, en, cn)| lang(zh, en, cn))
}
pub(super) fn child(ui: &mut Ui, id: impl std::hash::Hash, rect: Rect, horizontal: bool) -> Ui {
    let layout = if horizontal {
        Layout::left_to_right(Align::Center)
    } else {
        Layout::top_down(Align::Min)
    };
    let mut c = ui.new_child(UiBuilder::new().id_salt(id).max_rect(rect).layout(layout));
    c.set_clip_rect(rect.intersect(ui.clip_rect()));
    c
}
pub(super) fn tool(ui: &mut Ui, s: &str, tip: &str) -> bool {
    ui.add(
        egui::Button::new(RichText::new(s).size(15.))
            .frame(false)
            .min_size(vec2(18., 20.)),
    )
    .on_hover_text(tip)
    .clicked()
}
fn bar(rect: &mut Rect, h: f32, top: bool) -> Rect {
    let mut r = *rect;
    if top {
        r.max.y = (r.min.y + h).min(r.max.y);
        rect.min.y = r.max.y;
    } else {
        r.min.y = (r.max.y - h).max(r.min.y);
        rect.max.y = r.min.y;
    }
    r
}
pub(super) fn divider(
    ui: &Ui,
    id: impl std::hash::Hash,
    r: Rect,
    vertical: bool,
) -> Option<egui::Pos2> {
    let response = ui
        .interact(r, ui.id().with(id), Sense::drag())
        .on_hover_cursor(if vertical {
            egui::CursorIcon::ResizeHorizontal
        } else {
            egui::CursorIcon::ResizeVertical
        });
    ui.painter().rect_filled(
        r,
        0.,
        if response.hovered() || response.dragged() {
            ACCENT
        } else {
            ui.visuals().widgets.noninteractive.bg_stroke.color
        },
    );
    // A neighbouring scroll area can win egui's drag test at a narrow
    // boundary. Keep ownership when the primary press started on the grip.
    let captured = ui.input(|input| {
        let origin = input.pointer.press_origin()?;
        if input.pointer.primary_down() && r.contains(origin) {
            Some((origin, input.pointer.interact_pos()?))
        } else {
            None
        }
    });
    if let Some((origin, current)) = captured {
        if ui.ctx().layer_id_at(origin) == Some(ui.layer_id()) && !ui.memory(|m| m.any_popup_open())
        {
            return Some(current);
        }
    }
    response.interact_pointer_pos()
}

#[derive(Default)]
struct Plan {
    panels: Vec<(usize, Rect)>,
    lines: Vec<(usize, bool, Rect, Rect)>,
}
impl Plan {
    fn place(&mut self, nodes: &[GroupNode], i: usize, r: Rect) -> usize {
        match nodes[i] {
            GroupNode::Group { .. } => {
                self.panels.push((i, r));
                i + 1
            }
            GroupNode::Split { vertical, ratio } => {
                let (mut first, mut second, mut split) = (r, r, r);
                let f = ratio as f32 / 100.;
                if vertical {
                    let x = r.left() + r.width() * f;
                    first.max.x = x - 2.;
                    second.min.x = x + 2.;
                    split.min.x = x - 2.;
                    split.max.x = x + 2.;
                } else {
                    let y = r.top() + r.height() * f;
                    first.max.y = y - 2.;
                    second.min.y = y + 2.;
                    split.min.y = y - 2.;
                    split.max.y = y + 2.;
                }
                self.lines.push((i, vertical, split, r));
                let next = self.place(nodes, i + 1, first);
                self.place(nodes, next, second)
            }
        }
    }
    fn build(nodes: &[GroupNode], r: Rect, active: usize) -> Self {
        let mut plan = Self::default();
        plan.place(nodes, 0, r);
        if plan
            .panels
            .iter()
            .any(|(_, r)| r.width() < 225. || r.height() < 115.)
        {
            plan.panels = vec![(active, r)];
            plan.lines.clear();
        }
        plan
    }
}

impl Desk {
    pub(super) fn zh(&self) -> bool {
        self.config.workbench().language.starts_with("zh")
    }
    fn configure(&mut self, ctx: &egui::Context) {
        let settings = self.preview_settings();
        let key = (settings.light_ui, settings.ui_size);
        if self.style == Some(key) {
            return;
        }
        let mut style = egui::Style::default();
        let mut visuals = if key.0 {
            egui::Visuals::light()
        } else {
            egui::Visuals::dark()
        };
        if !key.0 {
            visuals.panel_fill = Color32::from_rgb(34, 39, 49);
            visuals.window_fill = Color32::from_rgb(38, 44, 54);
            visuals.extreme_bg_color = Color32::from_rgb(23, 28, 37);
            visuals.faint_bg_color = Color32::from_rgb(40, 47, 59);
            visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(45, 52, 65);
            visuals.widgets.noninteractive.bg_stroke =
                Stroke::new(1.0_f32, Color32::from_rgb(53, 62, 75));
            visuals.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(199, 209, 221);
        }
        visuals.selection.bg_fill = if key.0 {
            Color32::from_rgb(178, 218, 250)
        } else {
            Color32::from_rgb(43, 82, 108)
        };
        style.visuals = visuals;
        style.spacing.item_spacing = vec2(4., 3.);
        style.spacing.button_padding = vec2(5., 2.);
        style.spacing.interact_size.y = 20.;
        for text in [egui::TextStyle::Body, egui::TextStyle::Button] {
            style
                .text_styles
                .insert(text, FontId::proportional(key.1 as f32));
        }
        ctx.set_style(style);
        self.style = Some(key);
    }
    pub(super) fn frame(&mut self, ctx: &egui::Context) {
        self.drain();
        self.configure(ctx);
        let zh = self.zh();
        if self.locked {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.centered_and_justified(|ui| {
                    if ui
                        .button(lang(
                            zh,
                            "WindTermRust   ·   Resume",
                            "WindTermRust   ·   恢复显示",
                        ))
                        .clicked()
                    {
                        self.locked = false;
                    }
                });
            });
            return;
        }
        let blocked = self.dialog.is_some()
            || ctx.wants_keyboard_input()
            || ctx.memory(|m| m.any_popup_open());
        if ctx.input(|i| i.pointer.delta() != Vec2::ZERO) {
            self.hidden_pointer = false;
        }
        for t in self.tabs.values_mut() {
            t.screen.hovered = false;
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let mut r = ui.max_rect();
                let bg = ui.visuals().panel_fill;
                let menu = bar(&mut r, 26., true);
                ui.painter().rect_filled(menu, 0., bg);
                self.menus(&mut child(ui, "menu", menu.shrink2(vec2(5., 0.)), true));
                let status = bar(&mut r, 22., false);
                ui.painter()
                    .rect_filled(status, 0., ui.visuals().extreme_bg_color);
                self.status(&mut child(ui, "status", status.shrink2(vec2(6., 0.)), true));
                if !self.focus && r.height() > 320. {
                    let commands = bar(&mut r, 27., false);
                    ui.painter().rect_filled(commands, 0., bg);
                    self.quickbar(&mut child(
                        ui,
                        "quick",
                        commands.shrink2(vec2(6., 0.)),
                        true,
                    ));
                }
                if self.search.open {
                    let search = bar(&mut r, 32., true);
                    ui.painter().rect_filled(search, 0., bg);
                    self.search_bar(&mut child(ui, "search", search.shrink2(vec2(6., 0.)), true));
                }
                let docks = self.groups.docks.clone();
                let show_bottom = !self.focus && docks.bottom && r.height() > 325.;
                if show_bottom && !docks.floating[2] {
                    let h = docks.bottom_height.min(r.height() - 180.);
                    let bottom = bar(&mut r, h, false);
                    let split = bar(&mut r, 4., false);
                    if let Some(pos) = divider(ui, "bottom grip", split, false) {
                        self.groups.docks.bottom_height = (bottom.bottom() - pos.y)
                            .clamp(82., (bottom.bottom() - r.top() - 180.).max(82.));
                    }
                    self.dock(ui, 2, bottom);
                }
                if !show_bottom {
                    self.shell_focus = false;
                }
                let both = r.width() >= 865.;
                for side in 0..2 {
                    let show = if side == 0 { docks.files } else { docks.right };
                    if !show
                        || self.focus
                        || docks.floating[side]
                        || r.width() < 595.
                        || (side == 1 && docks.files && !both)
                    {
                        continue;
                    }
                    let mut area = r;
                    let mut split = r;
                    let max = (r.width()
                        - 330.
                        - if side == 0 && both && docks.right {
                            190.
                        } else {
                            0.
                        })
                    .max(170.);
                    let w = if side == 0 {
                        docks.left_width
                    } else {
                        docks.right_width
                    }
                    .min(max);
                    if side == 0 {
                        area.max.x = r.left() + w;
                        split.min.x = area.right();
                        split.max.x = area.right() + 4.;
                        r.min.x = split.right();
                    } else {
                        area.min.x = r.right() - w;
                        split.max.x = area.left();
                        split.min.x = area.left() - 4.;
                        r.max.x = split.left();
                    }
                    if let Some(pos) = divider(ui, ("grip", side), split, true) {
                        if side == 0 {
                            self.groups.docks.left_width = (pos.x - area.left()).clamp(170., max);
                        } else {
                            self.groups.docks.right_width = (area.right() - pos.x).clamp(170., max);
                        }
                    }
                    self.dock(ui, side, area);
                }
                self.center(ui, r);
            });
        if !self.focus {
            for (side, show) in [
                self.groups.docks.files,
                self.groups.docks.right,
                self.groups.docks.bottom,
            ]
            .into_iter()
            .enumerate()
            {
                if show && self.groups.docks.floating[side] {
                    let mut open = true;
                    egui::Window::new(["Filer", "Sessions", "Tools"][side])
                        .id(egui::Id::new(("floating", side)))
                        .open(&mut open)
                        .default_size(if side == 2 {
                            vec2(600., 180.)
                        } else {
                            vec2(260., 420.)
                        })
                        .min_size(vec2(200., 120.))
                        .show(ctx, |ui| {
                            let r = ui.available_rect_before_wrap();
                            ui.allocate_space(r.size());
                            self.dock(ui, side, r);
                        });
                    if !open {
                        self.groups.docks.floating[side] = false;
                    }
                }
            }
        }
        if ctx.input(|i| i.pointer.any_released() || i.key_pressed(egui::Key::Escape)) {
            self.dragging = None;
        }
        if !blocked {
            self.keyboard(ctx);
        }
        if self.dialog.is_some() {
            self.modal(ctx);
        }
        if self.hidden_pointer
            && self
                .active()
                .is_some_and(|id| self.tabs[&id].screen.hovered)
            && !blocked
            && self.dialog.is_none()
            && !ctx.memory(|m| m.any_popup_open())
        {
            ctx.set_cursor_icon(egui::CursorIcon::None);
        }
    }

    fn menus(&mut self, ui: &mut Ui) {
        use Action::*;
        let zh = self.zh();
        let items: &[(&str, &str, &[Action])] = &[
            ("Session", "会话", &[Reconnect, CloseTab, CloseRight, Log]),
            ("Edit", "编辑", &[LocalInput, Sender, Sync]),
            ("Search", "搜索", &[Search, SearchAll, Pair, WebSearch]),
            ("Select", "选择", &[Tabs, TabColor]),
            ("Go", "转到", &[NextTab, NextPane, Follow]),
            (
                "View",
                "视图",
                &[Files, Sessions, Outline, Shell, Timestamps, Fold, Focus],
            ),
            ("Mode", "模式", &[Theme, Language, Lock]),
            ("Window", "窗口", &[Split, SplitHorizontal]),
            ("Help", "帮助", &[Palette]),
        ];
        let compact = ui.available_width() < 655.;
        let mut action = None;
        egui::menu::bar(ui, |ui| {
            for (i, &(en, cn, actions)) in items.iter().enumerate() {
                if compact && !matches!(i, 0 | 5 | 7) {
                    continue;
                }
                ui.menu_button(lang(zh, en, cn), |ui| {
                    ui.set_min_width(175.);
                    if i == 0 {
                        if ui
                            .button(lang(
                                zh,
                                "+  Local shell      Ctrl Shift T",
                                "+  本地 Shell",
                            ))
                            .clicked()
                        {
                            self.local();
                            ui.close_menu();
                        }
                        if ui.button(lang(zh, "New session…", "新建会话…")).clicked() {
                            self.new_profile();
                            ui.close_menu();
                        }
                        if ui.button(lang(zh, "Preferences…", "偏好设置…")).clicked() {
                            self.preferences();
                            ui.close_menu();
                        }
                        ui.separator();
                    }
                    if i == 1 {
                        if ui.button(lang(zh, "Copy", "复制")).clicked() {
                            if let Some(id) = self.active() {
                                self.copy(id);
                            }
                            ui.close_menu();
                        }
                        if ui.button(lang(zh, "Paste", "粘贴")).clicked() {
                            self.ctx
                                .send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                            ui.close_menu();
                        }
                    }
                    for &a in actions {
                        let shortcut = self
                            .config
                            .workbench()
                            .quick_bar
                            .iter()
                            .position(|&v| v == a)
                            .map(|n| format!("F{}", n + 1))
                            .unwrap_or_default();
                        if ui
                            .add(egui::Button::new(action_label(a, zh)).shortcut_text(shortcut))
                            .clicked()
                        {
                            action = Some(a);
                            ui.close_menu();
                        }
                    }
                    if i == 5 {
                        if ui.button(lang(zh, "Bottom panel", "底部面板")).clicked() {
                            self.groups.docks.bottom = !self.groups.docks.bottom;
                            ui.close_menu();
                        }
                        if ui.button(lang(zh, "Reset docks", "重置停靠区")).clicked() {
                            self.groups.docks = Default::default();
                            ui.close_menu();
                        }
                    }
                    if i == 7 {
                        if ui.button(lang(zh, "Merge groups", "合并标签组")).clicked() {
                            self.groups.merge();
                            ui.close_menu();
                        }
                        if ui.button(lang(zh, "Save layout", "保存布局")).clicked() {
                            self.save_layout();
                            ui.close_menu();
                        }
                    }
                    if i == 8 && ui.button(lang(zh, "About…", "关于…")).clicked() {
                        self.dialog = Some(Dialog::About);
                        ui.close_menu();
                    }
                });
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if tool(ui, "⚙", lang(zh, "Preferences", "偏好设置")) {
                    self.preferences();
                }
                if tool(ui, "▣", lang(zh, "Focus mode", "专注模式")) {
                    action = Some(Focus)
                }
                if ui.button(lang(zh, "⌕  Commands", "⌕  命令面板")).clicked() {
                    action = Some(Palette)
                }
            });
        });
        if let Some(a) = action {
            self.action(a);
        }
    }

    fn center(&mut self, ui: &mut Ui, r: Rect) {
        let Some(active) = self.groups.active() else {
            ui.painter()
                .rect_filled(r, 0., ui.visuals().extreme_bg_color);
            let mut c = child(ui, "welcome", r, false);
            let zh = self.zh();
            c.vertical_centered(|ui| {
                ui.add_space((r.height() * 0.32).max(8.));
                ui.heading(RichText::new("WindTermRust").size(25.).color(ACCENT));
                ui.add_space(14.);
                if ui
                    .button(lang(zh, "+   Local shell", "+   本地 Shell"))
                    .clicked()
                {
                    self.local();
                }
                if ui.button(lang(zh, "New session…", "新建会话…")).clicked() {
                    self.new_profile();
                }
            });
            return;
        };
        let nodes = self.groups.nodes().to_vec();
        let plan = Plan::build(&nodes, r, self.groups.group(active).unwrap());
        for (i, vertical, line, parent) in plan.lines {
            if let Some(pos) = divider(ui, ("split", i), line, vertical) {
                let ratio = if vertical {
                    (pos.x - parent.left()) / parent.width()
                } else {
                    (pos.y - parent.top()) / parent.height()
                };
                self.groups.ratio(i, (ratio * 100.).round() as u8);
            }
        }
        for (i, area) in plan.panels {
            let GroupNode::Group { tabs, selected } = &nodes[i] else {
                continue;
            };
            if self.tabs.contains_key(selected) {
                self.group(ui, area, *selected, tabs);
            }
        }
    }

    fn group(&mut self, ui: &mut Ui, mut r: Rect, id: Id, tabs: &[Id]) {
        let zh = self.zh();
        let row = bar(&mut r, 28., true);
        ui.painter()
            .rect_filled(row, 0., ui.visuals().extreme_bg_color);
        let mut tools = row;
        tools.min.x = tools.right() - if row.width() > 340. { 99. } else { 50. };
        let mut buttons = child(ui, ("tab tools", id), tools, true);
        if tool(&mut buttons, "+", lang(zh, "Local shell", "本地 Shell")) {
            self.select(id);
            self.local();
        }
        if tool(&mut buttons, "◫", lang(zh, "Split right", "向右分屏")) {
            self.split(id, Placement::Right);
        }
        if row.width() > 340. {
            if tool(&mut buttons, "⊟", lang(zh, "Split below", "向下分屏")) {
                self.split(id, Placement::Below);
            }
            if tool(&mut buttons, "⊞", lang(zh, "Merge groups", "合并标签组")) {
                self.groups.merge();
            }
        }
        let strip = Rect::from_min_max(row.min, tools.left_bottom());
        let mut strip_ui = child(ui, ("tabs", tabs[0]), strip, true);
        let mut before = None;
        let mut close = None;
        ScrollArea::horizontal()
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .drag_to_scroll(false)
            .show(&mut strip_ui, |ui| {
                ui.spacing_mut().item_spacing.x = 0.;
                for &tab in tabs {
                    if !self.tabs.contains_key(&tab) {
                        continue;
                    }
                    let title = self.title(tab).to_owned();
                    let font = FontId::proportional(13.);
                    let w = (ui
                        .painter()
                        .layout_no_wrap(title.clone(), font.clone(), Color32::WHITE)
                        .size()
                        .x
                        + 53.)
                        .clamp(92., 193.);
                    let (_, rect) = ui.allocate_space(vec2(w, 28.));
                    let mut label = rect;
                    label.max.x -= 21.;
                    let res =
                        ui.interact(label, ui.id().with(("tab", tab)), Sense::click_and_drag());
                    let chosen = id == tab;
                    let info = self.groups.info(tab).unwrap();
                    let color = info
                        .color
                        .map_or(ACCENT, |[r, g, b]| Color32::from_rgb(r, g, b));
                    if chosen || res.hovered() {
                        ui.painter().rect_filled(rect, 0., ui.visuals().panel_fill);
                    }
                    if chosen || info.color.is_some() {
                        ui.painter().hline(
                            rect.x_range(),
                            rect.top() + 1.,
                            (if chosen { 2.5 } else { 1. }, color),
                        );
                    }
                    ui.painter().circle_filled(
                        rect.left_center() + vec2(10., 0.),
                        3.5,
                        self.tabs[&tab].status.color(),
                    );
                    let fg = if chosen {
                        ui.visuals().strong_text_color()
                    } else {
                        ui.visuals().text_color()
                    };
                    ui.painter()
                        .with_clip_rect(label.intersect(ui.clip_rect()))
                        .text(
                            label.left_center() + vec2(19., 0.),
                            Align2::LEFT_CENTER,
                            &title,
                            font,
                            fg,
                        );
                    let mut x = child(
                        ui,
                        ("close", tab),
                        Rect::from_min_max(label.right_top(), rect.max),
                        true,
                    );
                    if tool(&mut x, "×", lang(zh, "Close", "关闭")) || res.middle_clicked() {
                        close = Some(tab);
                    }
                    if res.clicked() {
                        self.select(tab);
                    }
                    if res.double_clicked() {
                        self.select(tab);
                        self.local();
                    }
                    if res.drag_started() {
                        self.dragging = Some(tab);
                    }
                    if self.dragging.is_some() && res.contains_pointer() {
                        before = Some(tab);
                        ui.painter()
                            .vline(label.left() + 1., label.y_range(), (2., ACCENT));
                    }
                    res.on_hover_text(title).context_menu(|ui| {
                        if ui
                            .button(lang(zh, "Duplicate session", "复制为独立连接"))
                            .clicked()
                        {
                            self.select(tab);
                            let p = self.tabs[&tab].profile.clone();
                            self.open(p, self.groups.info(tab).unwrap().profile.clone());
                            ui.close_menu();
                        }
                        for a in [
                            Action::TabColor,
                            Action::Split,
                            Action::SplitHorizontal,
                            Action::Reconnect,
                            Action::CloseRight,
                            Action::CloseTab,
                        ] {
                            if ui.button(action_label(a, zh)).clicked() {
                                self.select(tab);
                                self.action(a);
                                ui.close_menu();
                            }
                        }
                        if ui.button(lang(zh, "Disconnect", "断开")).clicked() {
                            self.disconnect(tab);
                            ui.close_menu();
                        }
                    });
                }
                let free = ui.available_rect_before_wrap();
                if free.is_positive()
                    && ui
                        .interact(free, ui.id().with("blank"), Sense::click())
                        .double_clicked()
                {
                    self.select(id);
                    self.local();
                }
            });
        if let Some(tab) = close {
            self.close_request(vec![tab]);
        }
        if !self.tabs.contains_key(&id) {
            return;
        }
        let addr = bar(&mut r, 26., true);
        ui.painter().rect_filled(addr, 0., ui.visuals().panel_fill);
        let mut a = child(ui, ("address", id), addr.shrink2(vec2(5., 0.)), true);
        let t = self.tabs.get_mut(&id).unwrap();
        let status = t.status;
        a.colored_label(status.color(), format!("{:?}", t.profile.protocol));
        let width = (a.available_width() - if r.width() > 400. { 170. } else { 57. }).max(50.);
        let edit = a.add(
            TextEdit::singleline(&mut t.address)
                .desired_width(width)
                .hint_text("host:port"),
        );
        let go = edit.lost_focus() && a.input(|i| i.key_pressed(egui::Key::Enter));
        let address = t.address.clone();
        if tool(&mut a, "↻", lang(zh, "Reconnect", "重连")) {
            self.connect(id);
        }
        if tool(&mut a, "⌕", lang(zh, "Find", "查找")) {
            self.select(id);
            self.action(Action::Search);
        }
        if r.width() > 400. {
            a.add(egui::Label::new(RichText::new(status.label()).color(status.color())).truncate());
        }
        if go {
            self.select(id);
            if let Some(p) = self
                .config
                .sessions()
                .iter()
                .find(|p| p.name == address)
                .cloned()
            {
                self.open_profile(p);
            } else {
                self.quick_connect(&address);
            }
        }
        if self.tabs[&id].local {
            let line = bar(&mut r, 28., false);
            ui.painter().rect_filled(line, 0., ui.visuals().panel_fill);
            self.line_editor(&mut child(ui, ("line", id), line, true), id);
        }
        let mut term = child(ui, ("pane", id), r, false);
        self.viewport(&mut term, id, r);
        if self.active() == Some(id) {
            ui.painter().rect_stroke(
                r,
                0.,
                (
                    1.,
                    if self.broadcast {
                        WARN
                    } else {
                        ACCENT.gamma_multiply(0.5)
                    },
                ),
                egui::StrokeKind::Inside,
            );
        }
        if let (Some(source), Some(pos)) = (self.dragging, ui.input(|i| i.pointer.hover_pos())) {
            let (place, mut preview) = (
                if strip.contains(pos) {
                    before.map_or(Placement::End, Placement::Before)
                } else if !r.contains(pos) {
                    return;
                } else if pos.x < r.left() + r.width() * 0.23 {
                    Placement::Left
                } else if pos.x > r.right() - r.width() * 0.23 {
                    Placement::Right
                } else if pos.y < r.top() + r.height() * 0.23 {
                    Placement::Above
                } else if pos.y > r.bottom() - r.height() * 0.23 {
                    Placement::Below
                } else {
                    Placement::End
                },
                r,
            );
            match place {
                Placement::Left => preview.max.x = r.center().x,
                Placement::Right => preview.min.x = r.center().x,
                Placement::Above => preview.max.y = r.center().y,
                Placement::Below => preview.min.y = r.center().y,
                _ => {}
            }
            ui.painter()
                .rect_filled(preview, 2., ACCENT.gamma_multiply(0.25));
            if ui.input(|i| i.pointer.any_released() && !i.key_pressed(egui::Key::Escape)) {
                self.groups.relocate(source, id, place);
                self.dragging = None;
            }
        }
    }
}
