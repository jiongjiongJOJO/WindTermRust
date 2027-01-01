use std::{
    ffi::{OsStr, OsString},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use windterm_protocol::Endpoint;

use crate::{FileBrowserError, FileEntry, FileKind};

/// An OpenSSH batch request. Paths go only to the client's standard input.
#[derive(Clone, PartialEq, Eq)]
pub struct RemoteSftpCommand {
    client: SftpClient,
    script: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RemoteSftpOperation {
    List { remote: PathBuf },
    Upload { local: PathBuf, remote: PathBuf },
    Download { remote: PathBuf, local: PathBuf },
    Rename { from: PathBuf, to: PathBuf },
    Remove { remote: PathBuf },
    RemoveDirectory { remote: PathBuf },
    MakeDirectory { remote: PathBuf },
}

/// OpenSSH scp (modern SFTP transport) can carry file data while the
/// directory, size verification and publication operations stay in SFTP.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TransferMethod {
    #[default]
    Sftp,
    Scp,
}

/// One validated destination. No process starts until a request is executed.
#[derive(Clone, PartialEq, Eq)]
pub struct SftpClient {
    program: OsString,
    args: Vec<OsString>,
    method: TransferMethod,
}

impl SftpClient {
    pub fn new(endpoint: &Endpoint) -> Result<Self, FileBrowserError> {
        let (Endpoint::Sftp { host, port } | Endpoint::Ssh { host, port }) = endpoint else {
            return Err(FileBrowserError::UnsupportedEndpoint);
        };
        endpoint
            .validate()
            .map_err(|_| FileBrowserError::UnsupportedEndpoint)?;
        let mut args = vec![
            "-q".into(),
            "-oBatchMode=yes".into(),
            "-oStrictHostKeyChecking=yes".into(),
            "-oConnectTimeout=10".into(),
            "-oClearAllForwardings=yes".into(),
            "-oPermitLocalCommand=no".into(),
        ];
        args.extend([
            OsString::from("-oServerAliveInterval=15"),
            "-oServerAliveCountMax=3".into(),
            "-b".into(),
            "-".into(),
        ]);
        if let Some(port) = port {
            args.extend(["-P".into(), port.to_string().into()]);
        }
        let destination = host
            .parse::<std::net::Ipv6Addr>()
            .map_or_else(|_| host.clone(), |address| format!("[{address}]"));
        args.push(destination.into());
        Ok(Self {
            program: "sftp".into(),
            args,
            method: TransferMethod::Sftp,
        })
    }

    pub fn with_method(mut self, method: TransferMethod) -> Self {
        self.method = method;
        self
    }

    pub fn method(&self) -> TransferMethod {
        self.method
    }

    pub(crate) fn payload(
        &self,
        op: RemoteSftpOperation,
    ) -> Result<RemoteSftpCommand, FileBrowserError> {
        if self.method == TransferMethod::Sftp {
            return self.command(op);
        }
        use RemoteSftpOperation::*;
        let (local, remote, upload) = match op {
            Upload { local, remote } => (local, remote, true),
            Download { remote, local } => (local, remote, false),
            _ => return Err(FileBrowserError::InvalidPath),
        };
        // Derive the same destination and options, excluding the batch input.
        // Neither argument is interpolated into a command line.
        let mut args = self.args.clone();
        let batch = args
            .iter()
            .position(|a| a == "-b")
            .ok_or(FileBrowserError::UnsupportedEndpoint)?;
        args.drain(batch..=batch + 1);
        let host = args.pop().ok_or(FileBrowserError::UnsupportedEndpoint)?;
        let host = host.to_str().ok_or(FileBrowserError::InvalidPath)?;
        let path = remote.to_str().ok_or(FileBrowserError::InvalidPath)?;
        if path.is_empty() || path.chars().any(char::is_control) {
            return Err(FileBrowserError::InvalidPath);
        }
        #[cfg(windows)]
        let path = &path.replace('\\', "/");
        let mut target = format!("{host}:");
        if path.starts_with('~') {
            target.push_str("./");
        }
        for ch in path.chars() {
            // Only the remote source goes through the scp client's glob expansion.
            if !upload && matches!(ch, '*' | '?' | '[' | ']' | '\\') {
                target.push('\\');
            }
            target.push(ch);
        }
        args.extend(["-B".into(), "--".into()]);
        let mut paths = [local.into_os_string(), target.into()];
        if !upload {
            paths.reverse();
        }
        args.extend(paths);
        Ok(RemoteSftpCommand {
            client: Self {
                program: "scp".into(),
                args,
                method: self.method,
            },
            script: Vec::new(),
        })
    }

    pub fn list(&self, remote: impl AsRef<Path>) -> Result<Vec<FileEntry>, FileBrowserError> {
        self.list_with(remote.as_ref(), || Ok(()))
    }

    pub(crate) fn list_with(
        &self,
        remote: &Path,
        check: impl FnMut() -> Result<(), FileBrowserError>,
    ) -> Result<Vec<FileEntry>, FileBrowserError> {
        let bytes = self
            .command(RemoteSftpOperation::List {
                remote: remote.into(),
            })?
            .run(Some(REQUEST_TIMEOUT), check)?;
        parse_listing(remote, &bytes)
    }

    pub(crate) fn command(
        &self,
        operation: RemoteSftpOperation,
    ) -> Result<RemoteSftpCommand, FileBrowserError> {
        use RemoteSftpOperation::*;
        // Suppress command echoes on requests whose stdout carries data.
        // cd first so only immediate child names occur in the listing.
        let script = match operation {
            List { remote } => format!("@cd {}\n@ls -lan\n", quote_path(&remote)?),
            Upload { local, remote } => {
                format!("@put {} {}\n", quote_path(&local)?, quote_path(&remote)?)
            }
            Download { remote, local } => {
                format!("@get {} {}\n", quote_path(&remote)?, quote_path(&local)?)
            }
            Rename { from, to } => format!("rename {} {}\n", quote_path(&from)?, quote_path(&to)?),
            Remove { remote } => format!("rm {}\n", quote_path(&remote)?),
            RemoveDirectory { remote } => format!("rmdir {}\n", quote_path(&remote)?),
            MakeDirectory { remote } => format!("mkdir {}\n", quote_path(&remote)?),
        };
        self.batch(script)
    }

    pub(crate) fn batch(&self, script: String) -> Result<RemoteSftpCommand, FileBrowserError> {
        // Avoid splitting a command across OpenSSH's fixed-size input lines.
        if script.lines().any(|line| line.len() > 2046) {
            return Err(FileBrowserError::InvalidPath);
        }
        Ok(RemoteSftpCommand {
            client: self.clone(),
            script: script.into_bytes(),
        })
    }
}

impl std::fmt::Debug for RemoteSftpCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoteSftpCommand").finish_non_exhaustive()
    }
}

const MAX_OUTPUT: usize = 8 * 1024 * 1024;
pub(crate) const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

impl RemoteSftpCommand {
    pub fn build(
        endpoint: &Endpoint,
        operation: RemoteSftpOperation,
    ) -> Result<Self, FileBrowserError> {
        SftpClient::new(endpoint)?.command(operation)
    }

    pub fn program(&self) -> &OsStr {
        &self.client.program
    }

    pub fn args(&self) -> &[OsString] {
        &self.client.args
    }

    pub fn script(&self) -> &[u8] {
        &self.script
    }

    pub(crate) fn then(mut self, next: &Self) -> Self {
        self.script.extend_from_slice(next.script());
        self
    }

    /// Execute a validated operation and discard the client's raw output.
    pub fn execute(&self) -> Result<(), FileBrowserError> {
        self.run(Some(REQUEST_TIMEOUT), || Ok(())).map(drop)
    }

    pub(crate) fn run(
        &self,
        timeout: Option<Duration>,
        mut check: impl FnMut() -> Result<(), FileBrowserError>,
    ) -> Result<Vec<u8>, FileBrowserError> {
        check()?;
        let mut command = Command::new(self.program());
        command
            .args(self.args())
            .env("LC_ALL", "C.UTF-8")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        let mut child = BatchChild(command.spawn()?);
        let mut input = child.0.stdin.take().expect("piped stdin");
        let output = child.0.stdout.take().expect("piped stdout");
        let script = self.script.clone();
        // Drain concurrently even if the server sends a large directory.
        // The observer can still interrupt a blocked pipe or a stalled process.
        let reader = thread::Builder::new().spawn(move || {
            input.write_all(&script)?;
            drop(input);
            let mut bytes = Vec::new();
            output.take(MAX_OUTPUT as u64 + 1).read_to_end(&mut bytes)?;
            if bytes.len() > MAX_OUTPUT {
                Err(FileBrowserError::ListingTooLarge)
            } else {
                Ok(bytes)
            }
        })?;
        let start = Instant::now();
        let mut reader = Some(reader);
        let mut bytes = None;
        loop {
            check()?;
            if timeout.is_some_and(|limit| start.elapsed() >= limit) {
                return Err(FileBrowserError::Io(io::ErrorKind::TimedOut));
            }
            if reader.as_ref().is_some_and(thread::JoinHandle::is_finished) {
                bytes = Some(
                    reader
                        .take()
                        .unwrap()
                        .join()
                        .map_err(|_| FileBrowserError::SftpFailed)??,
                );
            }
            if let Some(status) = child.0.try_wait()? {
                if !status.success() {
                    return Err(FileBrowserError::SftpFailed);
                }
                if let Some(output) = bytes {
                    return Ok(output);
                }
            }
            thread::sleep(Duration::from_millis(20));
        }
    }
}

struct BatchChild(Child);

impl Drop for BatchChild {
    fn drop(&mut self) {
        if matches!(self.0.try_wait(), Ok(Some(_))) {
            return;
        }
        #[cfg(unix)]
        {
            use nix::{
                sys::signal::{Signal, killpg},
                unistd::Pid,
            };
            // The client launches a separate transport in the same process group.
            let _ = killpg(Pid::from_raw(self.0.id() as i32), Signal::SIGKILL);
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub(crate) fn quote_path(path: &Path) -> Result<String, FileBrowserError> {
    let path = path.to_str().ok_or(FileBrowserError::InvalidPath)?;
    if path.is_empty() || path.chars().any(char::is_control) {
        return Err(FileBrowserError::InvalidPath);
    }
    #[cfg(windows)]
    let path = match path.strip_prefix(r"\\?\UNC\") {
        Some(unc) => format!("//{unc}"),
        None => path.strip_prefix(r"\\?\").unwrap_or(path).to_owned(),
    }
    .replace('\\', "/");
    // OpenSSH parses its own quoting syntax, including backslashes inside quotes.
    let prefix = if path.starts_with(['-', '~']) {
        "./"
    } else {
        ""
    };
    Ok(format!(
        "'{prefix}{}'",
        path.replace('\\', "\\\\").replace('\'', "\\'")
    ))
}

pub(crate) fn parse_row(mut line: &str) -> Result<(FileKind, u64, &str), FileBrowserError> {
    use FileBrowserError::InvalidListing;
    // OpenSSH ls -ln has mode, links, owner, group, size, month, day, time/year.
    // Consume exactly one separator after the last field to preserve leading spaces.
    let mut fields = [""; 8];
    for field in &mut fields {
        (*field, line) = line
            .trim_start_matches(' ')
            .split_once(' ')
            .ok_or(InvalidListing)?;
    }
    if fields[0].len() != 10
        || !fields[0].as_bytes()[1..]
            .iter()
            .all(|b| b"rwxstST-".contains(b))
        || !fields[4].bytes().all(|b| b.is_ascii_digit())
        || line.is_empty()
        || line.chars().any(char::is_control)
    {
        return Err(InvalidListing);
    }
    let kind = match fields[0].as_bytes()[0] {
        b'-' => FileKind::File,
        b'd' => FileKind::Directory,
        b'l' => FileKind::Symlink,
        b'b' | b'c' | b'p' | b's' | b'?' => FileKind::Other,
        _ => return Err(InvalidListing),
    };
    let size = fields[4].parse().map_err(|_| InvalidListing)?;
    Ok((kind, size, line))
}

// An upload must not create an entry that breaks the next directory refresh.
pub(crate) fn listable_name(name: &str) -> bool {
    !name.is_empty()
        && !name.chars().any(char::is_control)
        && !name.contains(['/', '\\'])
        && !(cfg!(windows) && name.contains(':'))
        && Path::new(name).file_name() == Some(OsStr::new(name))
}

fn parse_listing(remote: &Path, bytes: &[u8]) -> Result<Vec<FileEntry>, FileBrowserError> {
    use FileBrowserError::InvalidListing;
    let text = std::str::from_utf8(bytes).map_err(|_| InvalidListing)?;
    let mut entries = Vec::new();
    for row in text.lines() {
        let (kind, size, name) = parse_row(row)?;
        if matches!(name, "." | "..") {
            continue;
        }
        if !listable_name(name) {
            return Err(InvalidListing);
        }
        // A long parent is repeated for every returned entry. Bound the
        // expanded paths as well as the bytes received from the client.
        if (entries.len() + 1) * remote.as_os_str().len() > MAX_OUTPUT {
            return Err(FileBrowserError::ListingTooLarge);
        }
        entries.push(FileEntry::remote(remote, name, kind, size));
    }
    FileEntry::sort(&mut entries);
    if entries
        .windows(2)
        .any(|pair| pair[0].name() == pair[1].name())
    {
        return Err(InvalidListing);
    }
    Ok(entries)
}

#[cfg(test)]
mod tests;
