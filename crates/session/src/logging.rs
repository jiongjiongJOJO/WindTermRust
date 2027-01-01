use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

use windterm_terminal::Terminal;

use crate::SessionId;

/// The active segment counts towards the file limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogLimits {
    max_bytes: usize,
    keep_files: u32,
}

impl LogLimits {
    pub fn new(max_bytes: usize, keep_files: u32) -> Option<Self> {
        // Even the smallest segment must accommodate a complete UTF-8 scalar.
        ((4..=1_073_741_824).contains(&max_bytes) && (1..=64).contains(&keep_files)).then_some(
            Self {
                max_bytes,
                keep_files,
            },
        )
    }
}

pub(super) struct SessionLog {
    pub directory: PathBuf,
    limits: LogLimits,
    file: File,
    segment: u64,
    written: usize,
    text: String,
}

fn segment_path(directory: &Path, number: u64) -> PathBuf {
    directory.join(format!("{number:08}.log"))
}

fn open_segment(directory: &Path, number: u64) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(segment_path(directory, number))
}

impl SessionLog {
    pub fn new(directory: &Path, id: SessionId, limits: LogLimits) -> io::Result<Self> {
        fs::create_dir_all(directory)?;
        // Each recording owns only its own numbered files. Simultaneous runs
        // and profiles with the same display name cannot clobber one another.
        let dir = tempfile::Builder::new()
            .prefix(&format!("session-{}-", id.get()))
            .tempdir_in(directory)?;
        let file = open_segment(dir.path(), 1)?;
        Ok(Self {
            directory: dir.keep(),
            limits,
            file,
            segment: 1,
            written: 0,
            text: String::new(),
        })
    }

    pub fn record(&mut self, term: &mut Terminal, bytes: &[u8]) -> io::Result<()> {
        self.text.clear();
        term.feed_recorded(bytes, &mut self.text);
        let mut text = self.text.as_str();
        while !text.is_empty() {
            let mut end = text.len().min(self.limits.max_bytes - self.written);
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            if end == 0 {
                self.segment += 1;
                self.file = open_segment(&self.directory, self.segment)?;
                self.written = 0;
                let keep = u64::from(self.limits.keep_files);
                if self.segment > keep {
                    fs::remove_file(segment_path(&self.directory, self.segment - keep))?;
                }
                continue;
            }
            self.file.write_all(&text.as_bytes()[..end])?;
            self.written += end;
            text = &text[end..];
        }
        Ok(())
    }
}
