use std::io::{self, Write};

use crossterm::{
    cursor::MoveTo,
    event::{KeyCode, KeyEvent, KeyModifiers},
    queue,
    style::{Attribute, Print, SetAttribute},
};
use windterm_workbench::{
    ExplorerAction, ExplorerPanel, ExplorerSide, FileBrowserError, FileEdit, FileKind,
    LocalFileBrowser, SftpClient, TransferDirection, TransferState,
};

use super::truncate;

#[derive(Default)]
pub(super) struct Files {
    pub visible: bool,
    panel: Option<ExplorerPanel>,
    error: Option<FileBrowserError>,
    prompt: Option<(FileEdit, String)>,
}

impl Files {
    pub fn toggle(&mut self, client: Option<SftpClient>) {
        self.visible = !self.visible;
        if self.visible && self.panel.is_none() {
            match LocalFileBrowser::new(".").and_then(|local| ExplorerPanel::new(local, client)) {
                Ok(panel) => self.panel = Some(panel),
                Err(error) => self.error = Some(error),
            }
        }
    }

    pub fn poll(&mut self) -> bool {
        if let Some(panel) = &mut self.panel {
            let before = (panel.is_busy(), panel.progress(), panel.is_listing());
            panel.poll();
            return before != (panel.is_busy(), panel.progress(), panel.is_listing());
        }
        false
    }

    pub fn key(&mut self, key: KeyEvent) {
        use ExplorerAction::*;
        if let Some((edit, name)) = &mut self.prompt {
            match key.code {
                KeyCode::Esc => self.prompt = None,
                KeyCode::Enter if *edit != FileEdit::Delete || name == "yes" => {
                    if let Some(panel) = &mut self.panel {
                        let _ = panel.edit(*edit, name);
                    }
                    self.prompt = None;
                }
                KeyCode::Backspace => {
                    name.pop();
                }
                KeyCode::Char(ch) if name.len() < 1024 && !ch.is_control() => name.push(ch),
                _ => {}
            }
            return;
        }
        if key.code == KeyCode::Esc {
            self.visible = false;
            return;
        }
        if key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
        {
            return;
        }
        let edit = match key.code {
            KeyCode::Char('n') => Some(FileEdit::CreateFile),
            KeyCode::Char('d') => Some(FileEdit::CreateDirectory),
            KeyCode::Char('m') => Some(FileEdit::Rename),
            KeyCode::Char('y') => Some(FileEdit::CopyLocal),
            KeyCode::Delete => Some(FileEdit::Delete),
            _ => None,
        };
        if let Some(edit) = edit {
            if self.panel.as_ref().is_some_and(|p| !p.is_busy()) {
                self.prompt = Some((edit, String::new()));
            }
            return;
        }
        let action = match key.code {
            KeyCode::Up => Move(-1),
            KeyCode::Down => Move(1),
            KeyCode::Home => Move(isize::MIN),
            KeyCode::End => Move(isize::MAX),
            KeyCode::Enter => Enter,
            KeyCode::Backspace => Parent,
            KeyCode::Tab => SwitchSide,
            KeyCode::Char('r') => Refresh,
            KeyCode::Char(' ') => ToggleMark,
            KeyCode::Char('p') => ToggleMethod,
            KeyCode::Char('o') => CycleConflict,
            KeyCode::Char('c') => Copy,
            KeyCode::Char('x') => Cancel,
            _ => return,
        };
        if let Some(panel) = &mut self.panel {
            let _ = panel.handle(action);
        }
    }

    pub fn draw(&self, out: &mut impl Write, cols: u16, rows: u16) -> io::Result<()> {
        let Some(panel) = &self.panel else {
            if let Some(error) = self.error {
                queue!(
                    out,
                    MoveTo(0, 1),
                    Print(truncate(&format!("Esc close  {error}"), cols.into()))
                )?;
            }
            return Ok(());
        };
        let height = rows.saturating_sub(4);
        if !panel.has_remote() || cols < 56 {
            draw_side(out, panel, panel.side(), 0, cols, height)?;
        } else {
            let half = cols / 2;
            draw_side(out, panel, ExplorerSide::Local, 0, half - 1, height)?;
            draw_side(out, panel, ExplorerSide::Remote, half, cols - half, height)?;
        }
        let status = match &self.prompt {
            Some((FileEdit::Delete, name)) => {
                format!("Delete selected entry? Type yes and Enter   {name}")
            }
            Some((edit, name)) => format!("{edit:?}   {name}_    Enter confirm  Esc cancel"),
            None if panel.has_remote() => format!(
                "{}   [{:?} / {:?}]",
                status(panel),
                panel.method(),
                panel.conflict()
            ),
            None => status(panel),
        };
        let help = if panel.has_remote() {
            "Tab side  Space mark  c copy  p protocol  o conflict  x cancel  n/d new  m rename  Del delete  Esc close"
        } else {
            "n file  d folder  m move  y copy  Del delete  Enter open  Backspace up  r refresh  Esc close"
        };
        queue!(
            out,
            MoveTo(0, rows.saturating_sub(2)),
            Print(truncate(&status, cols.into())),
            MoveTo(0, rows.saturating_sub(1)),
            Print(truncate(help, cols.into()))
        )
    }
}

fn status(panel: &ExplorerPanel) -> String {
    if let Some(error) = panel.error() {
        return error.to_string();
    }
    if panel.is_listing() {
        return "Loading remote directory...".into();
    }
    if let Some(progress) = panel.progress() {
        let action = match progress.direction {
            TransferDirection::Upload => "Upload",
            TransferDirection::Download => "Download",
        };
        let label = match progress.state {
            TransferState::Running => "running",
            TransferState::Finalizing => "finalizing",
            TransferState::Cancelling => "cancelling",
            TransferState::Succeeded => "complete",
            TransferState::Cancelled => "cancelled",
            TransferState::Failed(error) => return format!("{action} failed  {error}"),
        };
        return format!(
            "{action} {label}  {} / {} bytes",
            progress.transferred, progress.total
        );
    }
    if !panel.has_remote() {
        "Local files only  Remote files require an SFTP tab".into()
    } else if panel.side() == ExplorerSide::Local {
        "Copy selected file to remote".into()
    } else {
        "Copy selected file to local".into()
    }
}

fn draw_side(
    out: &mut impl Write,
    panel: &ExplorerPanel,
    side: ExplorerSide,
    x: u16,
    width: u16,
    height: u16,
) -> io::Result<()> {
    let active = panel.side() == side;
    let title = match side {
        ExplorerSide::Local => "Local",
        ExplorerSide::Remote => "Remote",
    };
    let focus = if active { '>' } else { ' ' };
    let heading = format!("{focus} {title}  {}", panel.directory(side).display());
    queue!(
        out,
        MoveTo(x, 1),
        SetAttribute(Attribute::Bold),
        Print(truncate(&heading, width.into())),
        SetAttribute(Attribute::Reset)
    )?;
    let selected = panel.selection(side);
    let first = (selected.unwrap_or(0) + 1).saturating_sub(height.into());
    let entries = panel.entries(side);
    if entries.is_empty() && height > 0 {
        queue!(
            out,
            MoveTo(x, 2),
            Print(truncate("  (empty)", width.into()))
        )?;
    }
    for (offset, entry) in entries.iter().skip(first).take(height.into()).enumerate() {
        let highlight = active && selected == Some(first + offset);
        let label = match entry.kind() {
            FileKind::Directory => format!("  {}/", entry.name()),
            FileKind::File => format!("  {}  {} B", entry.name(), entry.size()),
            FileKind::Symlink => format!("  {}  [link]", entry.name()),
            FileKind::Other => format!("  {}  [other]", entry.name()),
        };
        if highlight {
            queue!(out, SetAttribute(Attribute::Reverse))?;
        }
        queue!(
            out,
            MoveTo(x, offset as u16 + 2),
            Print(truncate(&label, width.into()))
        )?;
        if highlight {
            queue!(out, SetAttribute(Attribute::Reset))?;
        }
    }
    Ok(())
}
