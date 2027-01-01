use std::{collections::BTreeSet, path::PathBuf};

use serde::{Deserialize, Serialize};
use windterm_session::LogLimits;

/// Quick-bar slots are local operations. Their order assigns F1 through F12.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum QuickAction {
    Search,
    Outline,
    Fold,
    Timestamps,
    Log,
    Files,
    NextTab,
    Split,
    SplitHorizontal,
    NextPane,
    CloseTab,
    Follow,
    Palette,
    Sessions,
    Tabs,
    CloseRight,
    TabColor,
    Theme,
    Language,
    Focus,
    LocalInput,
    Sync,
    Sender,
    Shell,
    Pair,
    Lock,
    WebSearch,
    SearchAll,
    Reconnect,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct WorkbenchSettings {
    pub light_ui: bool,
    pub ui_size: u8,
    pub font_size: u8,
    pub line_numbers: bool,
    pub commands: Vec<QuickCommand>,
    pub quick_bar: Vec<QuickAction>,
    pub timestamps: bool,
    pub layout_file: Option<PathBuf>,
    pub choose_sessions: bool,
    pub language: String,
    pub delimiters: String,
    pub copy_on_select: bool,
    pub right_paste: bool,
    pub middle_paste: bool,
    pub hide_pointer: bool,
    pub opacity: u8,
    pub snippets: Vec<String>,
}

impl Default for WorkbenchSettings {
    fn default() -> Self {
        use QuickAction::*;
        Self {
            light_ui: false,
            ui_size: 13,
            font_size: 15,
            line_numbers: true,
            commands: vec![],
            quick_bar: vec![
                Search, Outline, Fold, Timestamps, Log, NextTab, NextPane, Split,
            ],
            timestamps: false,
            layout_file: None,
            choose_sessions: false,
            language: "en".into(),
            delimiters: "()[]{}".into(),
            copy_on_select: false,
            right_paste: false,
            middle_paste: false,
            hide_pointer: true,
            opacity: 100,
            snippets: Vec::new(),
        }
    }
}

impl WorkbenchSettings {
    pub(super) fn valid(&self) -> bool {
        (10..=24).contains(&self.ui_size)
            && (9..=40).contains(&self.font_size)
            && self.commands.len() <= 128
            && self.commands.iter().all(|q| {
                !q.label.trim().is_empty()
                    && q.label.len() <= 80
                    && q.group.len() <= 80
                    && q.icon.len() <= 24
                    && !q
                        .label
                        .chars()
                        .chain(q.group.chars())
                        .chain(q.icon.chars())
                        .any(char::is_control)
                    && !q.text.is_empty()
                    && q.text.len() <= 16384
                    && !q.text.contains('\0')
            })
            && self.language.len() <= 32
            && self
                .language
                .chars()
                .all(|ch| ch.is_ascii_alphabetic() || ch == '-')
            && (20..=100).contains(&self.opacity)
            && self.delimiters.chars().count() <= 64
            && self.delimiters.chars().count() % 2 == 0
            && self.delimiters.chars().collect::<BTreeSet<_>>().len()
                == self.delimiters.chars().count()
            && !self.delimiters.chars().any(char::is_control)
            && self.snippets.len() <= 128
            && self
                .snippets
                .iter()
                .all(|s| s.len() <= 1024 && !s.chars().any(char::is_control))
            && self.quick_bar.len() <= 12
            && self.quick_bar.iter().collect::<BTreeSet<_>>().len() == self.quick_bar.len()
            && self
                .layout_file
                .as_ref()
                .is_none_or(|path| path.file_name().is_some())
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Logging {
    pub automatic: bool,
    pub directory: PathBuf,
    pub max_bytes: usize,
    pub keep_files: u32,
}

impl Default for Logging {
    fn default() -> Self {
        Self {
            automatic: false,
            directory: "windterm-logs".into(),
            max_bytes: 4 * 1024 * 1024,
            keep_files: 5,
        }
    }
}

impl Logging {
    pub fn limits(&self) -> Option<LogLimits> {
        LogLimits::new(self.max_bytes, self.keep_files)
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct QuickCommand {
    pub group: String,
    pub icon: String,
    pub label: String,
    pub text: String,
}
