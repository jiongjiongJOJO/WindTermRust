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
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct WorkbenchSettings {
    pub quick_bar: Vec<QuickAction>,
    pub timestamps: bool,
    pub layout_file: Option<PathBuf>,
}

impl Default for WorkbenchSettings {
    fn default() -> Self {
        use QuickAction::*;
        Self {
            quick_bar: vec![
                Search, Outline, Fold, Timestamps, Log, NextTab, NextPane, Split,
            ],
            timestamps: false,
            layout_file: None,
        }
    }
}

impl WorkbenchSettings {
    pub(super) fn valid(&self) -> bool {
        self.quick_bar.len() <= 12
            && self.quick_bar.iter().collect::<BTreeSet<_>>().len() == self.quick_bar.len()
            && self
                .layout_file
                .as_ref()
                .is_none_or(|path| path.file_name().is_some())
    }
}

#[derive(Debug, Deserialize, Serialize)]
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
