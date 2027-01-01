//! Flat preorder keeps malformed snapshots bounded and avoids recursive deserialization.
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, Read, Write},
    path::Path,
};

use serde::{Deserialize, Serialize};
use windterm_session::SessionManager;

use super::{Direction, PaneId, PaneNode, TabId, WorkbenchLayout};

const MAX_BYTES: usize = 512 * 1024;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    version: u8,
    startup: BTreeSet<String>,
    active: usize,
    tabs: Vec<SavedTab>,
    panes: Vec<Node>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SavedTab {
    profile: String,
    title: Option<String>,
    color: Option<[u8; 3]>,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
enum Node {
    Tab { index: usize },
    Split { vertical: bool, ratio: u8 },
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid workbench layout")
}

impl PaneNode {
    fn save(&self, indices: &BTreeMap<TabId, usize>, output: &mut Vec<Node>) {
        match self {
            Self::Leaf { tab, .. } => output.push(Node::Tab {
                index: indices[tab],
            }),
            Self::Split {
                direction,
                ratio_percent,
                first,
                second,
                ..
            } => {
                output.push(Node::Split {
                    vertical: *direction == Direction::Vertical,
                    ratio: *ratio_percent,
                });
                first.save(indices, output);
                second.save(indices, output);
            }
        }
    }
}

impl WorkbenchLayout {
    fn profiles(&self, sessions: &SessionManager) -> io::Result<BTreeSet<String>> {
        self.tabs()
            .map(|tab| {
                sessions
                    .get(tab.session())
                    .map(|s| s.name().to_owned())
                    .map_err(|_| invalid())
            })
            .collect()
    }

    /// Only profile names and presentation state are persisted. Runtime IDs
    /// are regenerated because profiles may have moved in the configuration.
    pub fn save(&self, path: &Path, startup: &Self, sessions: &SessionManager) -> io::Result<()> {
        let startup = startup.profiles(sessions)?;
        if self.tabs.is_empty() || startup.len() > 256 {
            return Err(invalid());
        }
        let mut indices = BTreeMap::new();
        let mut tabs = Vec::new();
        for tab in self.tabs() {
            let profile = sessions.get(tab.session()).map_err(|_| invalid())?.name();
            if !startup.contains(profile) {
                return Err(invalid());
            }
            indices.insert(tab.id(), tabs.len());
            tabs.push(SavedTab {
                profile: profile.to_owned(),
                title: (tab.title() != profile).then(|| tab.title().to_owned()),
                color: tab.color(),
            });
        }
        let mut panes = Vec::new();
        self.root
            .as_ref()
            .ok_or_else(invalid)?
            .save(&indices, &mut panes);
        let data = toml::to_string(&Snapshot {
            version: 1,
            startup,
            active: indices[&self.active_tab.ok_or_else(invalid)?],
            tabs,
            panes,
        })
        .map_err(|_| invalid())?;
        if data.len() > MAX_BYTES {
            return Err(invalid());
        }

        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent)?;
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        file.write_all(data.as_bytes())?;
        file.as_file().sync_all()?;
        file.persist(path).map_err(|error| error.error)?;
        Ok(())
    }

    /// Restore against the available startup profiles. A changed profile set
    /// invalidates the snapshot, so new startup entries won't disappear.
    pub fn load(
        path: &Path,
        startup: &Self,
        sessions: &SessionManager,
    ) -> io::Result<Option<Self>> {
        match fs::symlink_metadata(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Ok(meta) if meta.is_file() => (),
            _ => return Err(invalid()),
        }
        let file = File::open(path)?;
        let mut data = String::new();
        file.take(MAX_BYTES as u64 + 1).read_to_string(&mut data)?;
        if data.len() > MAX_BYTES {
            return Err(invalid());
        }
        let saved: Snapshot = toml::from_str(&data).map_err(|_| invalid())?;
        if saved.version != 1
            || !(1..=256).contains(&saved.tabs.len())
            || saved.panes.len() >= saved.tabs.len() * 2
        {
            return Err(invalid());
        }
        if saved.startup != startup.profiles(sessions)? {
            return Ok(None);
        }
        let mut layout = Self::default();
        let mut tabs = Vec::new();
        for tab in saved.tabs {
            let session = sessions.find(&tab.profile).ok_or_else(invalid)?;
            if !saved.startup.contains(&tab.profile) {
                return Err(invalid());
            }
            let id = layout
                .open_tab(session, tab.title.unwrap_or(tab.profile))
                .map_err(|_| invalid())?;
            layout.set_tab_color(id, tab.color).map_err(|_| invalid())?;
            tabs.push(id);
        }
        let active = *tabs.get(saved.active).ok_or_else(invalid)?;
        let mut seen = BTreeSet::new();
        let mut stack = Vec::new();
        for (i, node) in saved.panes.into_iter().enumerate().rev() {
            let id = PaneId(i as u64 + 1);
            layout.next_pane = layout.next_pane.max(id.0);
            let pane = match node {
                Node::Tab { index } if seen.insert(index) => PaneNode::Leaf {
                    id,
                    tab: *tabs.get(index).ok_or_else(invalid)?,
                },
                Node::Split { vertical, ratio } if (10..=90).contains(&ratio) => PaneNode::Split {
                    id,
                    direction: if vertical {
                        Direction::Vertical
                    } else {
                        Direction::Horizontal
                    },
                    ratio_percent: ratio,
                    first: Box::new(stack.pop().ok_or_else(invalid)?),
                    second: Box::new(stack.pop().ok_or_else(invalid)?),
                },
                _ => return Err(invalid()),
            };
            stack.push(pane);
        }
        if stack.len() != 1 || !seen.contains(&saved.active) {
            return Err(invalid());
        }
        layout.root = stack.pop();
        layout.activate_tab(active).map_err(|_| invalid())?;
        Ok(Some(layout))
    }
}
