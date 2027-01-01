//! A modal multi-select before starting any connection.
use super::*;
use crossterm::{cursor::MoveTo, queue, style::Print};
use std::io::Write;

pub(super) struct Picker {
    index: usize,
    profiles: Vec<(SessionId, String, bool)>,
}

impl Picker {
    pub fn new(config: &Config, sessions: &SessionManager) -> Self {
        Self {
            index: 0,
            profiles: config
                .sessions()
                .iter()
                .map(|p| (sessions.find(&p.name).unwrap(), p.name.clone(), p.startup))
                .collect(),
        }
    }

    pub fn draw(&self, out: &mut impl Write, cols: u16, rows: u16, zh: bool) -> io::Result<()> {
        let title = if zh {
            "选择会话  空格勾选  回车启动  Esc 退出"
        } else {
            "Choose sessions  Space toggle  Enter start  Esc exit"
        };
        queue!(out, MoveTo(0, 0), Print(truncate(title, cols.into())))?;
        let height = usize::from(rows.saturating_sub(1));
        let first = (self.index + 1).saturating_sub(height);
        for (index, (_, name, selected)) in
            self.profiles.iter().enumerate().skip(first).take(height)
        {
            let row = format!(
                "{} [{}] {name}",
                if index == self.index { ">" } else { " " },
                if *selected { "x" } else { " " }
            );
            queue!(
                out,
                MoveTo(0, (index + 1 - first) as u16),
                Print(truncate(&row, cols.into()))
            )?;
        }
        Ok(())
    }
}

impl Desktop<'_> {
    pub(super) fn choose(&mut self, event: Event) -> Result<bool, Box<dyn Error>> {
        let picker = self.picker.as_mut().unwrap();
        match event {
            Event::Resize(cols, rows) => self.size = (cols, rows),
            Event::Key(key) if key.kind != KeyEventKind::Release => match key.code {
                KeyCode::Esc => return Ok(true),
                KeyCode::Up => picker.index = picker.index.saturating_sub(1),
                KeyCode::Down => picker.index = (picker.index + 1).min(picker.profiles.len() - 1),
                KeyCode::Char(' ') => {
                    let selected = &mut picker.profiles[picker.index].2;
                    *selected = !*selected;
                }
                KeyCode::Enter => {
                    let mut layout = WorkbenchLayout::default();
                    let mut ids = Vec::new();
                    for (id, name, selected) in &picker.profiles {
                        if *selected {
                            layout.open_tab(*id, name)?;
                            ids.push(*id);
                        }
                    }
                    if ids.is_empty() {
                        return Ok(false);
                    }
                    let opts = self.config.terminal();
                    if ids.len() * opts.columns() * opts.rows() > 1_048_576 {
                        return Ok(false);
                    }
                    self.layout = layout;
                    self.picker = None;
                    self.resize()?;
                    for id in ids {
                        self.start_tab(id)?;
                    }
                }
                _ => {}
            },
            _ => {}
        }
        Ok(false)
    }
}
