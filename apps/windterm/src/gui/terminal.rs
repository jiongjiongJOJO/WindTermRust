//! Native terminal viewport. Columns, selection, mouse reports and IME share
//! one transform. Only changed rows need a new set of glyph layouts.
use super::*;
use egui::{Painter, PointerButton as Button, Stroke};
use std::{ops::Range, sync::Arc};
use windterm_config::Theme;
use windterm_terminal::{CellWidth, CursorShape, MouseTracking, Row, Screen};
use windterm_workbench::{SearchHit, utc_time};

type Point = (u64, usize);
type Selection = (Point, Point);

#[derive(Default)]
pub(super) struct ScreenState {
    pub selection: Option<Selection>,
    pub preedit: String,
    pub sections: Vec<Range<u64>>,
    pub outline_dirty: bool,
    pub outline_at: Option<Instant>,
    pub pair: Option<[SearchHit; 2]>,
    pub hovered: bool,
    stamp: Option<(Theme, Vec2, f32, u8, bool)>,
    cache: BTreeMap<u64, PaintRow>,
    origin: u64,
    mouse: Option<Button>,
    wheel: f32,
}

struct Glyph {
    x: f32,
    galley: Arc<egui::Galley>,
    bold: bool,
    blink: bool,
}
#[derive(Default)]
struct PaintRow {
    backgrounds: Vec<(f32, f32, Color32)>,
    glyphs: Vec<Glyph>,
    rules: Vec<(f32, f32, f32, Color32)>,
    blinking: bool,
}

fn rgb(Rgb(r, g, b): Rgb) -> Color32 {
    Color32::from_rgb(r, g, b)
}
fn rgba(Rgb(r, g, b): Rgb, opacity: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, (u16::from(opacity) * 255 / 100) as u8)
}

impl PaintRow {
    fn layout(p: &Painter, row: &Row, theme: &Theme, font: &FontId, cell: Vec2) -> Self {
        let mut result = Self::default();
        let cells = row.cells();
        let mut start = 0;
        while start < cells.len() {
            let style = cells[start].style;
            let mut end = start + 1;
            while end < cells.len() && cells[end].style == style {
                end += 1;
            }
            let colors = theme.resolve(style);
            let x = start as f32 * cell.x;
            let right = end as f32 * cell.x;
            if colors.background != theme.background {
                result.backgrounds.push((x, right, rgb(colors.background)));
            }
            if !style.hidden {
                let mut fg = rgb(colors.foreground);
                if style.dim {
                    fg = fg.gamma_multiply(0.6)
                }
                if style.underline {
                    result.rules.push((x, right, cell.y - 2., fg));
                }
                if style.strikethrough {
                    result.rules.push((x, right, cell.y * 0.55, fg));
                }
                let mut at = start;
                while at < end {
                    let c = &cells[at];
                    if c.width == CellWidth::Continuation || c.visible_text() == " " {
                        at += 1;
                        continue;
                    }
                    let first = at;
                    let mut text = c.visible_text().to_owned();
                    at += 1;
                    // Monospace ASCII can share a single layout. Position wider
                    // graphemes independently to preserve their VT column.
                    if text.is_ascii() {
                        while at < end && cells[at].visible_text().is_ascii() {
                            text.push_str(cells[at].visible_text());
                            at += 1;
                        }
                        text.truncate(text.trim_end().len());
                    }
                    let job = egui::text::LayoutJob::single_section(
                        text,
                        egui::TextFormat {
                            font_id: font.clone(),
                            color: fg,
                            italics: style.italic,
                            ..Default::default()
                        },
                    );
                    let galley = p.layout_job(job);
                    result.glyphs.push(Glyph {
                        x: first as f32 * cell.x,
                        galley,
                        bold: style.bold,
                        blink: style.blink,
                    });
                    result.blinking |= style.blink;
                }
            }
            start = end;
        }
        result
    }
    fn paint(&self, p: &Painter, pos: egui::Pos2, height: f32, on: bool) {
        for &(a, b, c) in &self.backgrounds {
            p.rect_filled(
                Rect::from_min_max(pos + vec2(a, 0.), pos + vec2(b, height)),
                0.,
                c,
            );
        }
        for g in &self.glyphs {
            if g.blink && !on {
                continue;
            }
            let origin = pos + vec2(g.x, (height - g.galley.size().y) * 0.5);
            p.galley(origin, g.galley.clone(), Color32::WHITE);
            if g.bold {
                p.galley(origin + vec2(0.65, 0.), g.galley.clone(), Color32::WHITE);
            }
        }
        for &(a, b, y, c) in &self.rules {
            p.line_segment(
                [pos + vec2(a, y), pos + vec2(b, y)],
                Stroke::new(1.0_f32, c),
            );
        }
    }
}

fn ordered((a, b): Selection) -> Selection {
    if a > b { (b, a) } else { (a, b) }
}
fn selected_range(selection: Selection, line: u64, row: &Row) -> Option<Range<usize>> {
    let ((a, x), (b, y)) = ordered(selection);
    if !(a..=b).contains(&line) {
        return None;
    }
    let cells = row.cells();
    let mut left = if a == line { x.min(cells.len()) } else { 0 };
    let mut right = if b == line {
        (y + 1).min(cells.len())
    } else {
        cells.len()
    };
    if cells
        .get(left)
        .is_some_and(|c| c.width == CellWidth::Continuation)
    {
        left = left.saturating_sub(1)
    }
    if cells
        .get(right)
        .is_some_and(|c| c.width == CellWidth::Continuation)
    {
        right += 1
    }
    Some(left..right)
}
pub(super) fn selection(screen: &Screen, selection: Option<Selection>) -> Option<String> {
    let selected = ordered(selection?);
    let ((a, _), (b, _)) = selected;
    let mut text = String::new();
    for line in a..=b {
        let row = screen.line(line)?;
        let range = selected_range(selected, line, row)?;
        let before = text.len();
        for c in &row.cells()[range] {
            text.push_str(c.visible_text());
        }
        text.truncate(before + text[before..].trim_end_matches(' ').len());
        if line < b {
            text.push('\n');
        }
        if text.len() > MAX_SEND {
            return None;
        }
    }
    (!text.is_empty()).then_some(text)
}

struct Grid {
    area: Rect,
    cell: Vec2,
    cols: usize,
    rows: usize,
}
impl Grid {
    fn point(&self, pos: egui::Pos2) -> (usize, usize) {
        let delta = pos - self.area.min;
        (
            ((delta.x / self.cell.x) as usize).min(self.cols - 1),
            ((delta.y / self.cell.y) as usize).min(self.rows - 1),
        )
    }
    fn rect(&self, line: usize, columns: Range<usize>) -> Rect {
        Rect::from_min_size(
            self.area.min
                + vec2(
                    columns.start as f32 * self.cell.x,
                    line as f32 * self.cell.y,
                ),
            vec2(columns.len() as f32 * self.cell.x, self.cell.y),
        )
    }
}

impl Desk {
    pub(super) fn viewport(&mut self, ui: &mut Ui, id: Id, rect: Rect) {
        if rect.width() < 20. || rect.height() < 12. {
            return;
        }
        let tab = &self.tabs[&id];
        let cfg = self.preview_settings();
        let theme = tab
            .profile
            .theme
            .as_deref()
            .and_then(|name| {
                self.config
                    .themes()
                    .find(|(n, _)| *n == name)
                    .map(|(_, t)| t)
            })
            .unwrap_or(self.config.theme())
            .clone();
        let font = FontId::monospace(cfg.font_size as f32);
        let px = ui.ctx().pixels_per_point();
        let snap = |v: f32| (v * px).round() / px;
        let cell = ui.fonts(|f| {
            vec2(
                snap(f.glyph_width(&font, 'M')),
                snap(f.row_height(&font) + 2.),
            )
        });
        let line_numbers = cfg.line_numbers && rect.width() > 260. && id != SHELL;
        let times = tab.view.timestamps && rect.width() > 370.;
        let gutter = if line_numbers { 45. } else { 0. } + if times { 65. } else { 0. };
        let area = Rect::from_min_max(
            pos2(snap(rect.left() + gutter + 7.), snap(rect.top() + 3.)),
            rect.max - vec2(10., 3.),
        );
        let grid = Grid {
            area,
            cell,
            cols: ((area.width() / cell.x) as usize).clamp(1, 1024),
            rows: ((area.height() / cell.y) as usize).clamp(1, 1024),
        };
        let p = ui.painter().with_clip_rect(rect);
        p.rect_filled(rect, 0., rgba(theme.background, cfg.opacity));
        let response = ui.interact(
            rect,
            ui.make_persistent_id(("terminal", id)),
            Sense::click_and_drag(),
        );
        if response.clicked() || response.drag_started() || response.is_pointer_button_down_on() {
            self.select(id);
        }
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
        }
        self.resize(id, grid.cols, grid.rows);
        let active =
            self.active() == Some(id) && self.dialog.is_none() && !ui.ctx().wants_keyboard_input();
        let cfg = self.config.workbench();
        let tab = self.tabs.get_mut(&id).unwrap();
        tab.screen.hovered = response.hovered();
        let dirty = self.sessions.take_dirty_rows(tab.sid).ok().flatten();
        let Some(term) = self.sessions.get(tab.sid).unwrap().terminal() else {
            p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                tab.status.label(),
                FontId::proportional(14.),
                rgb(theme.foreground),
            );
            return;
        };
        let screen = term.screen();
        let modes = term.modes();
        let range = screen.line_range();
        let origin = range.end - screen.rows().len() as u64;
        let state = &mut tab.screen;
        let stamp = (theme.clone(), cell, px, cfg.font_size, term.is_alternate());
        if state.stamp.as_ref() != Some(&stamp) || state.origin != origin {
            if state.stamp.as_ref().is_some_and(|last| last.4 != stamp.4) {
                state.selection = None;
                tab.view.follow();
            }
            state.cache.clear();
            state.stamp = Some(stamp);
            state.origin = origin;
        }
        if let Some(damage) = dirty {
            state.outline_dirty = true;
            state.pair = None;
            for y in damage {
                state.cache.remove(&(origin + y as u64));
            }
        }
        let mut reports = Vec::new();
        let tracking = modes.mouse != MouseTracking::Off && !ui.input(|i| i.modifiers.shift);
        let mut copy = false;
        if self.dialog.is_none() && self.dragging.is_none() && !ui.memory(|m| m.any_popup_open()) {
            if tracking && (response.hovered() || state.mouse.is_some()) {
                for e in ui.input(|i| i.events.clone()) {
                    use egui::Event::*;
                    let (pos, code, up) = match e {
                        PointerButton {
                            pos,
                            button,
                            pressed,
                            ..
                        } => {
                            state.mouse = pressed.then_some(button);
                            (pos, input::button(button), !pressed)
                        }
                        PointerMoved(pos)
                            if modes.mouse == MouseTracking::Motion
                                || (modes.mouse == MouseTracking::Drag
                                    && state.mouse.is_some()) =>
                        {
                            (pos, 32 + state.mouse.map_or(3, input::button), false)
                        }
                        MouseWheel { delta, .. } => (
                            ui.input(|i| i.pointer.hover_pos()).unwrap_or(rect.min),
                            if delta.y > 0. { 64 } else { 65 },
                            false,
                        ),
                        _ => continue,
                    };
                    let (x, y) = grid.point(pos);
                    if let Some(bytes) =
                        input::mouse(code, up, x, y, modes.sgr_mouse, ui.input(|i| i.modifiers))
                    {
                        reports.push(bytes);
                    }
                }
            } else if !tracking {
                state.mouse = None;
                if response.hovered() {
                    state.wheel += ui.input(|i| i.smooth_scroll_delta.y) / cell.y;
                    let n = state.wheel.trunc() as isize;
                    if n != 0 {
                        tab.view.scroll(screen, -n, grid.rows);
                        state.wheel -= n as f32;
                    }
                    if (cfg.right_paste && response.secondary_clicked())
                        || (cfg.middle_paste && response.middle_clicked())
                    {
                        ui.ctx()
                            .send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                    }
                }
                if response.clicked() {
                    state.selection = None;
                }
                if response.drag_stopped() {
                    copy = cfg.copy_on_select;
                }
            }
        }
        let bar = Rect::from_min_max(pos2(rect.right() - 9., rect.top()), rect.max);
        if origin > range.start {
            let scroll = ui.interact(bar, ui.id().with(("scroll", id)), Sense::click_and_drag());
            if let Some(pos) = scroll.interact_pointer_pos() {
                let ratio = ((pos.y - bar.top()) / bar.height()).clamp(0., 1.);
                let target = range.start + ((origin - range.start) as f32 * ratio).round() as u64;
                if target >= origin {
                    tab.view.follow();
                } else {
                    tab.view.jump(screen, target);
                }
            }
        }
        let visible = tab.view.visible(screen, grid.rows);
        if !tracking && self.dialog.is_none() {
            let point = |pos| {
                let (x, y) = grid.point(pos);
                (visible[y.min(visible.len() - 1)], x)
            };
            if response.drag_started_by(Button::Primary) {
                if let Some(pos) = ui.input(|i| i.pointer.press_origin()) {
                    state.selection = Some((point(pos), point(pos)));
                }
            }
            if response.dragged_by(Button::Primary) || response.drag_stopped_by(Button::Primary) {
                if let (Some((_, end)), Some(pos)) =
                    (&mut state.selection, response.interact_pointer_pos())
                {
                    *end = point(pos);
                }
            }
            if response.double_clicked() {
                if let Some(pos) = response.interact_pointer_pos() {
                    let (line, _) = point(pos);
                    state.selection = Some(((line, 0), (line, grid.cols - 1)));
                    copy = cfg.copy_on_select;
                }
            }
        }
        if copy {
            if let Some(text) = selection(screen, state.selection) {
                ui.ctx().copy_text(text);
            }
        }
        state
            .cache
            .retain(|line, _| visible.binary_search(line).is_ok());
        let muted = rgb(theme.foreground).gamma_multiply(0.53);
        if gutter > 0. {
            p.vline(
                rect.left() + gutter,
                rect.y_range(),
                Stroke::new(1.0_f32, muted.gamma_multiply(0.38)),
            );
        }
        if origin > range.start {
            let h = (bar.height() * visible.len() as f32 / (range.end - range.start) as f32)
                .max(16.)
                .min(bar.height());
            let ratio = (visible[0] - range.start) as f32 / (origin - range.start) as f32;
            p.rect_filled(
                Rect::from_min_size(bar.min + vec2(1., (bar.height() - h) * ratio), vec2(6., h)),
                2.,
                muted,
            );
        }
        let time = ui.input(|i| i.time);
        let on = time.rem_euclid(1.1) < 0.55;
        let mut blink = false;
        let cursor = screen.cursor();
        let text_painter = p.with_clip_rect(area.intersect(rect));
        for (y, &line) in visible.iter().enumerate() {
            let Some(row) = screen.line(line) else {
                continue;
            };
            let pos = grid.rect(y, 0..1).min;
            let mid = pos.y + cell.y * 0.5;
            if times {
                if let Some(at) = row.timestamp() {
                    p.text(
                        pos2(rect.left() + 4., mid),
                        Align2::LEFT_CENTER,
                        utc_time(at),
                        FontId::monospace(11.),
                        muted,
                    );
                }
            }
            if line_numbers {
                p.text(
                    pos2(pos.x - 14., mid),
                    Align2::RIGHT_CENTER,
                    (line + 1).to_string(),
                    FontId::monospace(11.),
                    muted,
                );
            }
            let cached = state
                .cache
                .entry(line)
                .or_insert_with(|| PaintRow::layout(&text_painter, row, &theme, &font, cell));
            cached.paint(&text_painter, pos, cell.y, on);
            blink |= cached.blinking;
            if let Some(span) = state.selection.and_then(|s| selected_range(s, line, row)) {
                text_painter.rect_filled(
                    grid.rect(y, span),
                    0.,
                    Color32::from_rgba_unmultiplied(69, 160, 239, 105),
                );
            }
            for hit in tab
                .view
                .highlight()
                .into_iter()
                .chain(state.pair.iter().flatten())
                .filter(|h| h.line == line)
            {
                if let Some(value) = row.text().get(hit.bytes.clone()) {
                    let width = unicode_width::UnicodeWidthStr::width(value).max(1);
                    text_painter.rect_filled(
                        grid.rect(y, hit.column..hit.column + width),
                        1.,
                        Color32::from_rgba_unmultiplied(250, 166, 34, 120),
                    );
                }
            }
            let folded = tab.view.folded_lines(line);
            if folded > 0 {
                p.text(
                    pos2(rect.right() - 14., mid),
                    Align2::RIGHT_CENTER,
                    format!("+{folded}"),
                    FontId::monospace(12.),
                    ACCENT,
                );
            }
            if origin + cursor.row as u64 == line && tab.status == Status::Running {
                let r = grid.rect(y, cursor.column..cursor.column + 1);
                if active {
                    ui.ctx().output_mut(|o| {
                        o.ime = Some(egui::output::IMEOutput {
                            rect: area,
                            cursor_rect: r,
                        })
                    });
                    if !state.preedit.is_empty() {
                        let galley = p.layout_no_wrap(
                            state.preedit.clone(),
                            font.clone(),
                            rgb(theme.background),
                        );
                        p.rect_filled(
                            Rect::from_min_size(r.min, galley.size()),
                            0.,
                            rgb(theme.foreground),
                        );
                        p.galley(r.min, galley, rgb(theme.background));
                    }
                }
                blink |= active && modes.cursor_blink && modes.cursor_visible;
                if modes.cursor_visible
                    && (!active || on || !modes.cursor_blink)
                    && state.preedit.is_empty()
                {
                    let color = rgb(theme.cursor);
                    if active {
                        let cursor = match modes.cursor_shape {
                            CursorShape::Block => r,
                            CursorShape::Bar => Rect::from_min_size(r.min, vec2(2., r.height())),
                            CursorShape::Underline => {
                                Rect::from_min_max(r.left_bottom() - vec2(0., 2.), r.max)
                            }
                        };
                        text_painter.rect_filled(cursor, 0., color.gamma_multiply(0.77));
                    } else {
                        text_painter.rect_stroke(r, 0., (1., color), egui::StrokeKind::Inside);
                    }
                }
            }
        }
        if blink {
            ui.ctx()
                .request_repaint_after(Duration::from_secs_f64(0.56 - time.rem_euclid(0.55)));
        }
        for bytes in reports {
            self.send_to(id, bytes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn continuation_selection_preserves_graphemes_and_omits_hidden_text() {
        let mut term = Terminal::default();
        term.feed("a界e\u{301}\x1b[8mZ\x1b[0m\r\nb".as_bytes());
        let screen = term.screen();
        assert_eq!(
            selection(screen, Some(((0, 2), (0, 2)))).as_deref(),
            Some("界")
        );
        assert_eq!(
            selection(screen, Some(((1, 0), (0, 1)))).as_deref(),
            Some("界e\u{301}\nb")
        );
    }
}
