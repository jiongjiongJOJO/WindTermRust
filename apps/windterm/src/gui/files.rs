use super::*;
use controls::{lang, tool};
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};
use windterm_workbench::{
    ExplorerAction as Op, ExplorerPanel, ExplorerSide as Side, FileBrowserError as FileError,
    FileEdit, FileKind, LocalFileBrowser, SftpClient, TransferState,
};

type FileResult = (Option<ExplorerPanel>, Option<FileError>);

#[derive(Default)]
pub(super) struct Filer {
    panel: Option<ExplorerPanel>,
    pending: Option<Receiver<FileResult>>,
    error: Option<FileError>,
    history: Vec<(Side, PathBuf)>,
    path: String,
}

impl Filer {
    pub fn busy(&self) -> bool {
        self.pending.is_some() || self.panel.as_ref().is_some_and(ExplorerPanel::is_busy)
    }
    fn start(
        &mut self,
        ctx: &egui::Context,
        op: impl FnOnce(&mut ExplorerPanel) -> Result<(), FileError> + Send + 'static,
    ) {
        if self.pending.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let panel = self.panel.take();
        let ctx = ctx.clone();
        self.error = None;
        self.pending = Some(rx);
        thread::spawn(move || {
            let load = || {
                let cwd = std::env::current_dir()?.canonicalize()?;
                let mut browser = LocalFileBrowser::new(cwd.ancestors().last().unwrap())?;
                browser.change_dir(cwd)?;
                ExplorerPanel::new(browser, None)
            };
            let result = match panel.map_or_else(load, Ok) {
                Ok(mut panel) => {
                    let error = op(&mut panel).err();
                    (Some(panel), error)
                }
                Err(e) => (None, Some(e)),
            };
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }
    fn apply(&mut self, ctx: &egui::Context, action: Op) {
        if let Some(panel) = &self.panel {
            if matches!(action, Op::Parent | Op::Enter) {
                self.history
                    .push((panel.side(), panel.directory(panel.side()).into()));
            }
        }
        self.start(ctx, move |p| p.handle(action));
    }
    pub fn edit(&mut self, ctx: &egui::Context, op: FileEdit, name: String) {
        self.start(ctx, move |p| p.edit(op, &name));
    }
    pub fn import(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>) {
        self.start(ctx, move |p| p.copy_into_local(&paths));
    }
    pub fn transfer(&mut self, ctx: &egui::Context) {
        self.apply(ctx, Op::Copy);
    }
    pub fn cancel_remote(&mut self) {
        if self.panel.as_ref().is_some_and(ExplorerPanel::has_remote) || self.pending.is_some() {
            *self = Self::default();
        }
    }
    pub fn poll(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok((panel, error)) => {
                    if let Some(p) = &panel {
                        self.path = p.directory(p.side()).to_string_lossy().into_owned();
                    }
                    self.panel = panel;
                    self.error = error;
                    self.pending = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.pending = None;
                    self.error = Some(FileError::Cancelled);
                }
                Err(TryRecvError::Empty) => return,
            }
        }
        if let Some(p) = &mut self.panel {
            if p.is_busy() {
                let old = p.directory(p.side()).to_owned();
                p.poll();
                if old != p.directory(p.side()) {
                    self.path = p.directory(p.side()).to_string_lossy().into_owned();
                }
                if p.is_busy() {
                    ctx.request_repaint_after(Duration::from_millis(60));
                }
            }
        }
    }
}
impl Drop for Filer {
    fn drop(&mut self) {
        if let Some(mut panel) = self.panel.take() {
            if panel.is_busy() {
                let _ = panel.handle(Op::Cancel);
                thread::spawn(move || drop(panel));
            }
        }
    }
}

impl Desk {
    pub(super) fn files(&mut self, ui: &mut Ui) {
        let zh = self.zh();
        let Some(id) = self.groups.active() else {
            ui.weak(lang(zh, "Open a tab to browse files", "打开标签后浏览文件"));
            return;
        };
        let t = self.tabs.get_mut(&id).unwrap();
        let remote = (t.status == Status::Running)
            .then(|| {
                t.profile
                    .endpoint()
                    .ok()
                    .and_then(|ep| SftpClient::new(&ep).ok())
            })
            .flatten();
        let f = &mut t.files;
        let Some(p) = &mut f.panel else {
            if f.pending.is_none() && f.error.is_none() {
                f.start(&self.ctx, |_| Ok(()));
            }
            if let Some(e) = f.error {
                ui.label(e.to_string());
                if ui.button(lang(zh, "Retry", "重试")).clicked() {
                    f.start(&self.ctx, |_| Ok(()));
                }
            } else {
                ui.spinner();
            }
            return;
        };
        let side = p.side();
        if side == Side::Local
            && !p.is_busy()
            && self.dialog.is_none()
            && ui.input(|i| {
                i.pointer
                    .hover_pos()
                    .is_some_and(|pos| ui.max_rect().contains(pos))
            })
        {
            let dropped: Vec<_> = ui.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|f| f.path.clone())
                    .take(128)
                    .collect()
            });
            if !dropped.is_empty() {
                self.dialog = Some(Dialog::Import(id, dropped));
            }
        }
        let mut op = None;
        let mut edit = None;
        let mut next_path = None;
        let mut back = false;
        let mut connect = false;
        ui.horizontal(|ui| {
            if ui
                .selectable_label(side == Side::Local, lang(zh, "Local", "本地"))
                .clicked()
                && side != Side::Local
            {
                op = Some(Op::SwitchSide);
            }
            if ui
                .add_enabled(
                    remote.is_some(),
                    egui::SelectableLabel::new(side == Side::Remote, lang(zh, "Remote", "远程")),
                )
                .on_disabled_hover_text(lang(
                    zh,
                    "Requires a connected SSH or SFTP session",
                    "需要已连接的 SSH 或 SFTP 会话",
                ))
                .clicked()
                && side != Side::Remote
            {
                if p.has_remote() {
                    op = Some(Op::SwitchSide);
                } else {
                    connect = true;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if tool(ui, "↻", lang(zh, "Refresh", "刷新")) {
                    op = Some(Op::Refresh);
                }
                if tool(ui, "↑", lang(zh, "Parent", "上级")) {
                    op = Some(Op::Parent);
                }
                if tool(ui, "←", lang(zh, "Back", "返回")) {
                    back = true;
                }
            });
        });
        let path_edit =
            ui.add(egui::TextEdit::singleline(&mut f.path).desired_width(f32::INFINITY));
        if path_edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            next_path = Some(PathBuf::from(&f.path));
        }
        ui.horizontal(|ui| {
            let dir = p.directory(side);
            ui.menu_button("…", |ui| {
                for parent in dir.ancestors().filter(|path| !path.as_os_str().is_empty()) {
                    if ui.button(parent.to_string_lossy()).clicked() {
                        next_path = Some(parent.to_owned());
                        ui.close_menu();
                    }
                }
            });
            if tool(ui, "+", lang(zh, "New file", "新建文件")) {
                edit = Some(FileEdit::CreateFile);
            }
            if tool(ui, "⊞", lang(zh, "New directory", "新建文件夹")) {
                edit = Some(FileEdit::CreateDirectory);
            }
            if p.has_remote() {
                if ui
                    .button(if side == Side::Local {
                        "↑ Upload"
                    } else {
                        "↓ Get"
                    })
                    .clicked()
                {
                    self.dialog = Some(Dialog::Transfer(id));
                }
            } else {
                ui.weak(lang(zh, "Local files", "本地文件"));
            }
        });
        if let Some(e) = p.error().or(f.error) {
            ui.colored_label(WARN, e.to_string());
        }
        if p.is_busy() {
            ui.horizontal(|ui| {
                ui.spinner();
                if ui.button(lang(zh, "Cancel", "取消")).clicked() {
                    let _ = p.handle(Op::Cancel);
                }
            });
        }
        ui.horizontal(|ui| {
            ui.strong(lang(zh, "Name", "名称"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.strong(lang(zh, "Size", "大小"))
            });
        });
        ui.separator();
        let mut clicked = None;
        let mut mark = false;
        let entries = p.entries(side);
        if entries.is_empty() && !p.is_busy() {
            ui.weak(lang(zh, "Empty folder", "空文件夹"));
        }
        egui::ScrollArea::vertical()
            .id_salt(("files", id, side as u8))
            .show_rows(ui, 20., entries.len(), |ui, range| {
                for i in range {
                    let file = &entries[i];
                    let selected = p.selection(side) == Some(i) || p.marked(side, i);
                    let dir = file.kind() == FileKind::Directory;
                    let (rect, res) = ui.allocate_exact_size(
                        vec2(ui.available_width(), 20.),
                        Sense::click_and_drag(),
                    );
                    if selected || res.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            2.,
                            if selected {
                                ui.visuals().selection.bg_fill
                            } else {
                                ui.visuals().faint_bg_color
                            },
                        );
                    }
                    let color = ui.visuals().text_color();
                    let font = FontId::proportional(12.5);
                    let at = rect.left_center();
                    if dir {
                        let mut folder = Rect::from_center_size(at + vec2(9., 1.), vec2(13., 9.));
                        let gold = Color32::from_rgb(226, 177, 84);
                        ui.painter().rect_filled(folder, 1., gold);
                        folder.max.x -= 6.;
                        folder.min.y -= 2.;
                        ui.painter().rect_filled(folder, 1., gold);
                    } else {
                        ui.painter().text(
                            at + vec2(9., 0.),
                            Align2::CENTER_CENTER,
                            "▧",
                            font.clone(),
                            ACCENT,
                        );
                        let size = file.size();
                        let label = if size >= 1048576 {
                            format!("{:.1} M", size as f64 / 1048576.)
                        } else if size >= 1024 {
                            format!("{} K", size / 1024)
                        } else {
                            size.to_string()
                        };
                        ui.painter().text(
                            rect.right_center() - vec2(4., 0.),
                            Align2::RIGHT_CENTER,
                            label,
                            FontId::monospace(11.),
                            color,
                        );
                    }
                    let clip = Rect::from_min_max(
                        rect.min,
                        rect.max - vec2(if dir { 3. } else { 54. }, 0.),
                    );
                    ui.painter()
                        .with_clip_rect(clip.intersect(ui.clip_rect()))
                        .text(
                            at + vec2(20., 0.),
                            Align2::LEFT_CENTER,
                            file.name(),
                            font,
                            color,
                        );
                    if res.clicked() || res.secondary_clicked() || res.drag_started() {
                        clicked = Some(i);
                        mark = ui.input(|i| i.modifiers.command);
                    }
                    if res.double_clicked() && dir {
                        op = Some(Op::Enter);
                    }
                    res.on_hover_text(file.name()).context_menu(|ui| {
                        if ui.button(lang(zh, "Copy path", "复制路径")).clicked() {
                            ui.ctx()
                                .copy_text(file.path().to_string_lossy().into_owned());
                            ui.close_menu();
                        }
                        for (action, en, cn) in [
                            (FileEdit::Rename, "Rename", "重命名"),
                            (FileEdit::CopyLocal, "Copy to…", "复制到…"),
                            (FileEdit::Delete, "Delete…", "删除…"),
                        ] {
                            if (side == Side::Local || action != FileEdit::CopyLocal)
                                && ui.button(lang(zh, en, cn)).clicked()
                            {
                                clicked = Some(i);
                                edit = Some(action);
                                ui.close_menu();
                            }
                        }
                        if ui
                            .button(lang(zh, "Mark / unmark", "标记 / 取消标记"))
                            .clicked()
                        {
                            clicked = Some(i);
                            mark = true;
                            ui.close_menu();
                        }
                    });
                }
            });
        if let Some(index) = clicked {
            let delta = index as isize - p.selection(side).unwrap_or_default() as isize;
            let _ = p.handle(Op::Move(delta));
            if mark {
                let _ = p.handle(Op::ToggleMark);
            }
        }
        if let Some(edit) = edit {
            let name = if matches!(
                edit,
                FileEdit::Rename | FileEdit::Delete | FileEdit::CopyLocal
            ) {
                p.selection(side)
                    .map(|i| p.entries(side)[i].name().to_string())
                    .unwrap_or_default()
            } else {
                String::new()
            };
            self.dialog = Some(Dialog::File(id, edit, name));
        }
        if back {
            if let Some(i) = f.history.iter().rposition(|(s, _)| *s == side) {
                next_path = Some(f.history.remove(i).1);
            }
        }
        if let Some(path) = next_path {
            if !back {
                f.history.push((side, p.directory(side).into()));
            }
            f.start(&self.ctx, move |p| p.navigate(path));
        } else if connect {
            if let Some(client) = remote {
                f.start(&self.ctx, move |p| p.open_remote(client));
            }
        } else if let Some(action) = op {
            f.apply(&self.ctx, action);
        }
    }

    pub(super) fn transfer_options(&mut self, ui: &mut Ui, id: Id) -> bool {
        let Some(p) = self.tabs.get_mut(&id).and_then(|t| t.files.panel.as_mut()) else {
            return false;
        };
        ui.label(format!(
            "{:?} → {:?}",
            p.side(),
            if p.side() == Side::Local {
                Side::Remote
            } else {
                Side::Local
            }
        ));
        ui.label(format!("Local  {}", p.directory(Side::Local).display()));
        ui.label(format!("Remote  {}", p.directory(Side::Remote).display()));
        if ui.button(format!("Method   {:?}", p.method())).clicked() {
            let _ = p.handle(Op::ToggleMethod);
        }
        if ui
            .button(format!("Conflict   {:?}", p.conflict()))
            .clicked()
        {
            let _ = p.handle(Op::CycleConflict);
        }
        !p.is_busy() && p.selection(p.side()).is_some()
    }

    pub(super) fn transfers(&mut self, ui: &mut Ui) {
        let zh = self.zh();
        let mut count = 0;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (&id, t) in &mut self.tabs {
                let Some(panel) = &mut t.files.panel else {
                    continue;
                };
                let Some(progress) = panel.progress() else {
                    continue;
                };
                count += 1;
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "{} #{id}   {:?}",
                        t.profile.name, progress.direction
                    ));
                    let fraction = progress.transferred as f32 / progress.total.max(1) as f32;
                    ui.add(
                        egui::ProgressBar::new(fraction)
                            .desired_width(170.)
                            .text(format!("{} / {}", progress.transferred, progress.total)),
                    );
                    ui.label(format!("{:?}", progress.state));
                    if panel.is_busy() {
                        if ui.button(lang(zh, "Cancel", "取消")).clicked() {
                            let _ = panel.handle(Op::Cancel);
                        }
                    } else if matches!(
                        progress.state,
                        TransferState::Cancelled | TransferState::Failed(_)
                    ) && ui.button(lang(zh, "Retry…", "重试…")).clicked()
                    {
                        self.dialog = Some(Dialog::Transfer(id));
                    }
                });
            }
            if count == 0 {
                ui.weak(lang(zh, "No transfers", "暂无传输任务"));
            }
        });
    }
}
