//! Explicit OpenSSH routing and forwarding. Limit forwards to loopback
//! listeners and build individual client arguments from validated fields.
use crate::endpoint::valid_host;
use portable_pty::CommandBuilder;
use serde::{Deserialize, Serialize};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SshOptions {
    pub multiplex: bool,
    pub x11: bool,
    pub jump: Vec<String>,
    pub proxy_command: Vec<String>,
    pub local: Vec<PortForward>,
    pub remote: Vec<PortForward>,
    pub dynamic: Vec<u16>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortForward {
    pub listen: u16,
    pub host: String,
    pub port: u16,
}

impl SshOptions {
    pub(crate) fn valid(&self) -> bool {
        self.jump.len() <= 8
            && self.jump.iter().all(|h| valid_host(h))
            && (self.jump.is_empty() || self.proxy_command.is_empty())
            && self.proxy_command.len() <= 32
            && self.proxy_command.iter().all(|arg| {
                !arg.is_empty()
                    && arg.len() <= 256
                    && arg
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._:/-[]".contains(&b))
                    || matches!(arg.as_str(), "%h" | "%p" | "%h:%p" | "[%h]:%p")
            })
            && self.local.len() + self.remote.len() + self.dynamic.len() <= 64
            && self
                .local
                .iter()
                .chain(&self.remote)
                .all(|f| f.listen != 0 && f.port != 0 && valid_host(&f.host))
            && !self.dynamic.contains(&0)
    }

    pub(crate) fn apply(&self, cmd: &mut CommandBuilder) {
        if self.multiplex {
            cmd.args([
                "-oControlMaster=auto",
                "-oControlPath=~/.ssh/windterm-%C",
                "-oControlPersist=30",
            ]);
        }
        if self.x11 {
            cmd.arg("-X");
        }
        if !self.jump.is_empty() {
            cmd.arg("-J");
            cmd.arg(
                self.jump
                    .iter()
                    .map(|h| literal(h))
                    .collect::<Vec<_>>()
                    .join(","),
            );
        }
        if !self.proxy_command.is_empty() {
            cmd.arg(format!("-oProxyCommand={}", self.proxy_command.join(" ")));
        }
        if self.local.is_empty() && self.remote.is_empty() && self.dynamic.is_empty() {
            cmd.arg("-oClearAllForwardings=yes");
        } else {
            cmd.arg("-oExitOnForwardFailure=yes");
            for (flag, rules) in [("-L", &self.local), ("-R", &self.remote)] {
                for rule in rules {
                    cmd.arg(flag);
                    cmd.arg(format!(
                        "127.0.0.1:{}:{}:{}",
                        rule.listen,
                        literal(&rule.host),
                        rule.port
                    ));
                }
            }
            for port in &self.dynamic {
                cmd.arg("-D");
                cmd.arg(format!("127.0.0.1:{port}"));
            }
        }
    }
}

fn literal(host: &str) -> String {
    if host.contains(':') {
        format!("[{host}]")
    } else {
        host.into()
    }
}
