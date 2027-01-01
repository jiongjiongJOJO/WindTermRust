//! Optional native presentation of the same workbench frame and input routes.
//! Only locally generated drawing commands reach the frame decoder.
use super::*;
use crossterm::event::MouseEvent;
use eframe::egui::{self, Color32, Pos2, Rect, Vec2};
use windterm_terminal::{Rgb, Terminal, TerminalOptions};

const CELL: Vec2 = Vec2::new(9., 19.);

pub(crate) fn run(config: &Config) -> Result<(), Box<dyn Error>> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1044., 665.])
            .with_min_inner_size([320., 190.])
            .with_transparent(config.workbench().opacity < 100),
        ..Default::default()
    };
    let desk = Desktop::new(config, (116, 35))?;
    eframe::run_native(
        "WindTermRust",
        options,
        Box::new(move |cc| {
            let mut fonts = egui::FontDefinitions::default();
            let family = egui::FontFamily::Monospace;
            for (i, path) in [
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
                "/System/Library/Fonts/PingFang.ttc",
                "C:/Windows/Fonts/msyh.ttc",
                "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
            ]
            .iter()
            .enumerate()
            {
                if let Ok(bytes) = std::fs::read(path) {
                    let name = format!("fallback{i}");
                    fonts
                        .font_data
                        .insert(name.clone(), egui::FontData::from_owned(bytes).into());
                    fonts.families.entry(family.clone()).or_default().push(name);
                }
            }
            cc.egui_ctx.set_fonts(fonts);
            Ok(Box::new(Window {
                desk,
                grid: Terminal::new(TerminalOptions::new(116, 35, 0).unwrap()),
                pointer: Pos2::ZERO,
                dragging: false,
                hidden: false,
                dirty: true,
            }))
        }),
    )
    .map_err(|_| "cannot run native window".into())
}

struct Window<'a> {
    desk: Desktop<'a>,
    grid: Terminal,
    pointer: Pos2,
    dragging: bool,
    hidden: bool,
    dirty: bool,
}

fn key_event(key: egui::Key, mods: egui::Modifiers) -> Option<KeyEvent> {
    use KeyCode::*;
    use egui::Key as K;
    let mut flags = KeyModifiers::NONE;
    flags.set(KeyModifiers::CONTROL, mods.ctrl || mods.mac_cmd);
    flags.set(KeyModifiers::ALT, mods.alt);
    flags.set(KeyModifiers::SHIFT, mods.shift);
    let code = match key {
        K::Enter => Enter,
        K::ArrowLeft => Left,
        K::ArrowRight => Right,
        K::ArrowUp => Up,
        K::ArrowDown => Down,
        K::Home => Home,
        K::End => End,
        K::Backspace => Backspace,
        K::Escape => Esc,
        K::Delete => Delete,
        K::PageUp => PageUp,
        K::PageDown => PageDown,
        K::Insert => Insert,
        K::Tab if mods.shift => BackTab,
        K::Tab => Tab,
        k if (K::F1..=K::F12).contains(&k) => F((k as u8) - (K::F1 as u8) + 1),
        k if flags.intersects(KeyModifiers::ALT | KeyModifiers::CONTROL) => Char(match k {
            K::CloseBracket => ']',
            K::OpenBracket => '[',
            K::Space => ' ',
            K::Minus => '-',
            K::Equals => '=',
            k if k.name().len() == 1 => k.name().chars().next()?.to_ascii_lowercase(),
            _ => return None,
        }),
        _ => return None,
    };
    Some(KeyEvent::new(code, flags))
}

impl Window<'_> {
    fn mouse(&self, kind: MouseEventKind) -> Event {
        Event::Mouse(MouseEvent {
            kind,
            column: (self.pointer.x / CELL.x) as u16,
            row: (self.pointer.y / CELL.y) as u16,
            modifiers: KeyModifiers::NONE,
        })
    }

    fn input(&mut self, event: egui::Event) -> Result<bool, Box<dyn Error>> {
        use egui::Event as E;
        let event = match event {
            E::Copy | E::Cut if !self.desk.locked && !self.desk.selected.is_empty() => {
                self.desk.copy_selection();
                return Ok(false);
            }
            E::Copy => Event::Key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)),
            E::Paste(text) => Event::Paste(text),
            E::Text(text) => {
                self.hidden = self.desk.config.workbench().hide_pointer;
                for ch in text.chars().filter(|c| !c.is_control()) {
                    self.desk.event(Event::Key(KeyEvent::new(
                        KeyCode::Char(ch),
                        KeyModifiers::NONE,
                    )))?;
                }
                return Ok(false);
            }
            E::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => {
                self.hidden = self.desk.config.workbench().hide_pointer;
                let Some(key) = key_event(key, modifiers) else {
                    return Ok(false);
                };
                Event::Key(key)
            }
            E::PointerMoved(pos) => {
                self.pointer = pos;
                self.hidden = false;
                if !self.dragging {
                    return Ok(false);
                }
                self.mouse(MouseEventKind::Drag(MouseButton::Left))
            }
            E::PointerButton {
                pos,
                button,
                pressed,
                ..
            } => {
                self.pointer = pos;
                self.hidden = false;
                let b = match button {
                    egui::PointerButton::Primary => {
                        self.dragging = pressed;
                        MouseButton::Left
                    }
                    egui::PointerButton::Middle => MouseButton::Middle,
                    egui::PointerButton::Secondary => MouseButton::Right,
                    _ => return Ok(false),
                };
                self.mouse(if pressed {
                    MouseEventKind::Down(b)
                } else {
                    MouseEventKind::Up(b)
                })
            }
            E::MouseWheel { delta, .. } => self.mouse(if delta.y > 0. {
                MouseEventKind::ScrollUp
            } else {
                MouseEventKind::ScrollDown
            }),
            _ => return Ok(false),
        };
        self.desk.event(event)
    }

    fn step(&mut self, ctx: &egui::Context) -> Result<bool, Box<dyn Error>> {
        let size = ctx.screen_rect().size();
        let cols = (size.x / CELL.x).clamp(8., 512.) as u16;
        let rows = (size.y / CELL.y).clamp(5., 512.) as u16;
        if self.desk.size != (cols, rows) {
            self.grid.resize(cols.into(), rows.into())?;
            self.desk.event(Event::Resize(cols, rows))?;
            self.dirty = true;
        }
        self.dirty |= self.desk.drain()?;
        for event in ctx.input(|i| i.events.clone()) {
            if self.input(event)? {
                return Ok(true);
            }
            self.dirty = true;
        }
        if self.desk.copy_pending && !self.desk.locked {
            ctx.copy_text(self.desk.clipboard.clone());
            self.desk.copy_pending = false;
        }
        if self.hidden {
            ctx.set_cursor_icon(egui::CursorIcon::None);
        }
        if self.dirty {
            let mut frame = Vec::new();
            self.desk.draw(&mut frame)?;
            self.grid.feed(&frame);
            self.dirty = false;
        }
        let theme = self
            .desk
            .config
            .themes()
            .find(|(name, _)| *name == self.desk.theme)
            .unwrap()
            .1;
        let painter = ctx.layer_painter(egui::LayerId::background());
        let alpha = (u16::from(self.desk.config.workbench().opacity) * 255 / 100) as u8;
        let bg = |Rgb(r, g, b)| Color32::from_rgba_unmultiplied(r, g, b, alpha);
        painter.rect_filled(ctx.screen_rect(), 0., bg(theme.background));
        let font = egui::FontId::monospace(15.);
        for (y, row) in self.grid.screen().rows().iter().enumerate() {
            for (x, cell) in row.cells().iter().enumerate() {
                let pos = Pos2::new(x as f32 * CELL.x, y as f32 * CELL.y);
                let colors = theme.resolve(cell.style);
                if colors.background != theme.background {
                    painter.rect_filled(Rect::from_min_size(pos, CELL), 0., bg(colors.background));
                }
                if !cell.visible_text().trim().is_empty() {
                    let Rgb(r, g, b) = colors.foreground;
                    painter.text(
                        pos,
                        egui::Align2::LEFT_TOP,
                        cell.visible_text(),
                        font.clone(),
                        Color32::from_rgb(r, g, b),
                    );
                }
            }
        }
        Ok(false)
    }
}

impl eframe::App for Window<'_> {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.; 4]
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if self.step(ctx).unwrap_or(true) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint_after(Duration::from_millis(16));
    }
}
