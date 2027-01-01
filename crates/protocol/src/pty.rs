use std::{
    io::Write,
    net::Ipv6Addr,
    sync::mpsc::{self, SyncSender, TrySendError},
    thread,
    time::{Duration, Instant},
};

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use windterm_terminal::TerminalOptions;

use crate::{Endpoint, Error, Incoming, Reader};

pub(crate) struct Process {
    master: Option<Box<dyn MasterPty + Send>>,
    exit: Option<u32>,
    writer: SyncSender<Vec<u8>>,
    child: Box<dyn Child + Send + Sync>,
}

fn size(options: TerminalOptions) -> PtySize {
    PtySize {
        rows: options.rows() as u16,
        cols: options.columns() as u16,
        pixel_width: 0,
        pixel_height: 0,
    }
}

fn command(endpoint: &Endpoint) -> Result<CommandBuilder, Error> {
    let command = match endpoint {
        Endpoint::Tmux { name } => {
            let mut cmd = CommandBuilder::new("tmux");
            cmd.args(["new-session", "-A", "-s", name]);
            cmd
        }
        Endpoint::Custom { program, args } => {
            let mut cmd = CommandBuilder::new(program);
            cmd.args(args);
            cmd
        }
        Endpoint::Shell { program, args } => match program {
            Some(path) => {
                let mut cmd = CommandBuilder::new(path);
                cmd.args(args);
                cmd
            }
            None => CommandBuilder::new_default_prog(),
        },
        Endpoint::SshConfigured { host, port, .. }
        | Endpoint::Ssh { host, port }
        | Endpoint::Sftp { host, port } => {
            let files = matches!(endpoint, Endpoint::Sftp { .. });
            let mut cmd = CommandBuilder::new(if files { "sftp" } else { "ssh" });
            cmd.args([
                "-q",
                "-oBatchMode=yes",
                "-oStrictHostKeyChecking=yes",
                "-oConnectTimeout=10",
                "-oPermitLocalCommand=no",
            ]);
            if let Endpoint::SshConfigured { options, .. } = endpoint {
                options.apply(&mut cmd);
            } else {
                cmd.arg("-oClearAllForwardings=yes");
            }
            if !files {
                cmd.arg("-tt");
            }
            if let Some(port) = port {
                cmd.arg(if files { "-P" } else { "-p" });
                cmd.arg(port.to_string());
            }
            // sftp otherwise interprets the first colon as the start of a path.
            if files && host.parse::<Ipv6Addr>().is_ok() {
                cmd.arg(format!("[{host}]"));
            } else {
                cmd.arg(host);
            }
            cmd
        }
        _ => return Err(Error::InvalidEndpoint),
    };
    Ok(command)
}

impl Process {
    pub(crate) fn spawn(
        endpoint: &Endpoint,
        options: TerminalOptions,
        events: SyncSender<Incoming>,
    ) -> Result<(Self, Reader), Error> {
        let mut cmd = command(endpoint)?;
        cmd.env("TERM", options.terminal_type().name());
        let pair = native_pty_system()
            .openpty(size(options))
            .map_err(|_| Error::Open)?;
        let reader = pair.master.try_clone_reader().map_err(|_| Error::Open)?;
        let mut sink = pair.master.take_writer().map_err(|_| Error::Open)?;
        let (writer, input) = mpsc::sync_channel::<Vec<u8>>(128);
        // A PTY can stop reading while it waits for space to echo output.
        // Never hold up the output consumer waiting for that same PTY.
        thread::Builder::new()
            .name("windterm-pty-write".into())
            .spawn(move || {
                for bytes in input {
                    if let Err(error) = sink.write_all(&bytes).and_then(|()| sink.flush()) {
                        let _ = events.send(Err(error.into()));
                        break;
                    }
                }
            })?;
        let child = pair.slave.spawn_command(cmd).map_err(|_| Error::Open)?;
        drop(pair.slave);
        Ok((
            Self {
                master: Some(pair.master),
                exit: None,
                writer,
                child,
            },
            reader,
        ))
    }

    pub(crate) fn send(&mut self, data: &[u8]) -> Result<(), Error> {
        self.writer.try_send(data.to_vec()).map_err(|e| match e {
            TrySendError::Full(_) => Error::Busy,
            TrySendError::Disconnected(_) => Error::Closed,
        })
    }

    pub(crate) fn resize(&self, options: TerminalOptions) -> Result<(), Error> {
        if let Some(master) = &self.master {
            master.resize(size(options)).map_err(|_| Error::Resize)?;
        }
        Ok(())
    }

    // EOF can precede the exit status. Never wait indefinitely on the UI thread.
    pub(crate) fn status(&mut self, timeout: Duration) -> Result<Option<u32>, Error> {
        if self.exit.is_some() {
            return Ok(self.exit);
        }
        let start = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait()? {
                self.exit = Some(status.exit_code());
                // On Windows the pseudoconsole can keep its output pipe open
                // after the child has exited. Close it off-thread: closing can
                // itself wait for the bounded read queue to drain.
                #[cfg(windows)]
                if let Some(master) = self.master.take() {
                    thread::Builder::new()
                        .name("windterm-conpty-close".into())
                        .spawn(move || drop(master))?;
                }
                return Ok(self.exit);
            }
            let left = timeout.saturating_sub(start.elapsed());
            if left.is_zero() {
                return Ok(None);
            }
            std::thread::sleep(left.min(Duration::from_millis(5)));
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        if self.exit.is_none() && matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openssh_clients_have_distinct_destination_and_port_syntax() {
        for (target, name, flag, host) in [
            (
                Endpoint::Ssh {
                    host: "::1".into(),
                    port: Some(2222),
                },
                "ssh",
                "-p",
                "::1",
            ),
            (
                Endpoint::Sftp {
                    host: "::1".into(),
                    port: Some(2222),
                },
                "sftp",
                "-P",
                "[::1]",
            ),
        ] {
            let cmd = command(&target).unwrap();
            let args: Vec<_> = cmd.get_argv().iter().map(|a| a.to_str().unwrap()).collect();
            assert_eq!(args[0], name);
            assert!(args.ends_with(&[flag, "2222", host]));
            assert_eq!(args.contains(&"-tt"), name == "ssh");
            assert!(args.contains(&"-oStrictHostKeyChecking=yes"));
            assert!(args.contains(&"-oBatchMode=yes"));
        }
    }

    #[test]
    fn aliases_keep_the_system_port_and_shell_arguments_are_literal() {
        let cmd = command(&Endpoint::Ssh {
            host: "test-host".into(),
            port: None,
        })
        .unwrap();
        assert_eq!(cmd.get_argv().last().unwrap(), "test-host");
        assert!(!cmd.get_argv().iter().any(|arg| arg == "-p"));
        let cmd = command(&Endpoint::Shell {
            program: Some("app".into()),
            args: vec!["one two".into(), "a;b".into()],
        })
        .unwrap();
        assert_eq!(cmd.get_argv().len(), 3);
        assert_eq!(cmd.get_argv()[1], "one two");
        assert_eq!(cmd.get_argv()[2], "a;b");
        assert_eq!(
            Endpoint::Shell {
                program: None,
                args: vec!["x".into()]
            }
            .validate(),
            Err(Error::InvalidEndpoint)
        );
    }
}

#[cfg(test)]
mod routing_tests {
    use super::*;
    use crate::{PortForward, SshOptions};

    #[test]
    fn validated_multiplex_jump_and_loopback_forwarding_arguments() {
        let rule = PortForward {
            listen: 2222,
            host: "::1".into(),
            port: 23,
        };
        let mut options = SshOptions {
            multiplex: true,
            x11: true,
            jump: vec!["first".into(), "second".into()],
            local: vec![rule.clone()],
            remote: vec![rule],
            dynamic: vec![1080],
            ..Default::default()
        };
        let endpoint = |options| Endpoint::SshConfigured {
            host: "test.invalid".into(),
            port: None,
            options: Box::new(options),
        };
        let ep = endpoint(options.clone());
        ep.validate().unwrap();
        let cmd = command(&ep).unwrap();
        let args: Vec<_> = cmd.get_argv().iter().map(|a| a.to_str().unwrap()).collect();
        for flag in [
            "-X",
            "-L",
            "-R",
            "-D",
            "-J",
            "first,second",
            "127.0.0.1:2222:[::1]:23",
            "-oControlMaster=auto",
        ] {
            assert!(args.contains(&flag));
        }
        options.proxy_command = vec!["relay".into(), "%h".into(), "%p".into()];
        assert!(endpoint(options.clone()).validate().is_err());
        options.jump.clear();
        endpoint(options.clone()).validate().unwrap();
        options.proxy_command.push("bad;arg".into());
        assert!(endpoint(options).validate().is_err());
        assert!(
            Endpoint::Tmux {
                name: "-bad".into()
            }
            .validate()
            .is_err()
        );
    }
}
