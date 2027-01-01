//! A tab refers to one running instance. Moving it never reconnects a transport.
//! Flat preorder keeps depth checks independent of the TOML deserializer.
use super::{Direction, PaneNode, WorkbenchLayout, valid_title};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Read, Write},
    path::Path,
};
use windterm_session::SessionManager;

const LIMIT: usize = 512 * 1024;
pub type Instance = u64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    Before(Instance),
    End,
    Left,
    Right,
    Above,
    Below,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TabInfo {
    pub profile: String,
    pub title: Option<String>,
    pub color: Option<[u8; 3]>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum GroupNode {
    Split {
        vertical: bool,
        ratio: u8,
    },
    Group {
        tabs: Vec<Instance>,
        selected: Instance,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Docks {
    pub files: bool,
    pub right: bool,
    pub bottom: bool,
    pub left_width: f32,
    pub right_width: f32,
    pub bottom_height: f32,
    pub outline_fraction: f32,
    pub floating: [bool; 3],
}

impl Default for Docks {
    fn default() -> Self {
        Self {
            files: true,
            right: true,
            bottom: true,
            left_width: 234.,
            right_width: 230.,
            bottom_height: 132.,
            outline_fraction: 0.54,
            floating: [false; 3],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Groups {
    version: u8,
    nodes: Vec<GroupNode>,
    tabs: BTreeMap<String, TabInfo>,
    active: Option<Instance>,
    pub docks: Docks,
}

impl Default for Groups {
    fn default() -> Self {
        Self {
            version: 2,
            nodes: Vec::new(),
            tabs: BTreeMap::new(),
            active: None,
            docks: Docks::default(),
        }
    }
}

fn bad() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid desktop layout")
}

impl Groups {
    pub fn nodes(&self) -> &[GroupNode] {
        &self.nodes
    }
    pub fn active(&self) -> Option<Instance> {
        self.active
    }
    pub fn info(&self, id: Instance) -> Option<&TabInfo> {
        self.tabs.get(&id.to_string())
    }
    pub fn rename(&mut self, id: Instance, name: String) -> bool {
        let Ok(title) = valid_title(name) else {
            return false;
        };
        let Some(info) = self.tabs.get_mut(&id.to_string()) else {
            return false;
        };
        info.title = Some(title);
        true
    }
    pub fn color(&mut self, id: Instance, color: Option<[u8; 3]>) {
        if let Some(tab) = self.tabs.get_mut(&id.to_string()) {
            tab.color = color;
        }
    }
    pub fn replace_reference(&mut self, old: &str, new: &str) {
        for tab in self.tabs.values_mut().filter(|t| t.profile == old) {
            tab.profile = new.to_owned();
        }
    }
    pub fn ids(&self) -> impl Iterator<Item = Instance> + '_ {
        self.nodes
            .iter()
            .flat_map(|n| match n {
                GroupNode::Group { tabs, .. } => tabs.as_slice(),
                _ => &[],
            })
            .copied()
    }
    pub fn group(&self, id: Instance) -> Option<usize> {
        self.nodes
            .iter()
            .position(|n| matches!(n, GroupNode::Group{tabs,..} if tabs.contains(&id)))
    }
    pub fn peers(&self, id: Instance) -> &[Instance] {
        match self.group(id).and_then(|i| self.nodes.get(i)) {
            Some(GroupNode::Group { tabs, .. }) => tabs,
            _ => &[],
        }
    }
    pub fn select(&mut self, id: Instance) {
        if let Some(i) = self.group(id) {
            if let GroupNode::Group { selected, .. } = &mut self.nodes[i] {
                *selected = id;
            }
            self.active = Some(id);
        }
    }
    pub fn insert(&mut self, id: Instance, profile: String) -> bool {
        if self.tabs.len() >= 256 || self.info(id).is_some() || id == 0 || id > i64::MAX as u64 {
            return false;
        }
        self.tabs.insert(
            id.to_string(),
            TabInfo {
                profile,
                title: None,
                color: None,
            },
        );
        if let Some(i) = self.active.and_then(|t| self.group(t)) {
            if let GroupNode::Group { tabs, selected } = &mut self.nodes[i] {
                tabs.push(id);
                *selected = id;
            }
        } else {
            self.nodes.push(GroupNode::Group {
                tabs: vec![id],
                selected: id,
            });
        }
        self.active = Some(id);
        true
    }
    fn detach(&mut self, id: Instance) {
        let Some(i) = self.group(id) else { return };
        let GroupNode::Group { tabs, selected } = &mut self.nodes[i] else {
            return;
        };
        let index = tabs.iter().position(|t| *t == id).unwrap();
        tabs.remove(index);
        if tabs.is_empty() {
            // Find the parent by skipping complete left subtrees backwards.
            let mut skip = 0;
            let parent = (0..i).rev().find(|&p| match self.nodes[p] {
                GroupNode::Group { .. } => {
                    skip += 1;
                    false
                }
                GroupNode::Split { .. } if skip > 1 => {
                    skip -= 1;
                    false
                }
                GroupNode::Split { .. } => true,
            });
            self.nodes.remove(i);
            if let Some(p) = parent {
                self.nodes.remove(p);
            }
            if self.active == Some(id) {
                self.active = self.nodes.iter().find_map(|node| match node {
                    GroupNode::Group { selected, .. } => Some(*selected),
                    _ => None,
                });
            }
        } else if *selected == id {
            *selected = tabs[index.min(tabs.len() - 1)];
            if self.active == Some(id) {
                self.active = Some(*selected);
            }
        }
    }
    pub fn close(&mut self, id: Instance) {
        self.detach(id);
        self.tabs.remove(&id.to_string());
    }
    /// Target is a stable tab, never an index invalidated by detaching the source.
    pub fn relocate(&mut self, id: Instance, target: Instance, placement: Placement) -> bool {
        if self.info(id).is_none() || self.info(target).is_none() {
            return false;
        }
        let Some(&anchor) = self.peers(target).iter().find(|&&t| t != id) else {
            return false;
        };
        if let Placement::Before(t) = placement {
            if t == id || !self.peers(anchor).contains(&t) {
                return false;
            }
        }
        let mut next = self.clone();
        next.detach(id);
        let i = next.group(anchor).unwrap();
        if matches!(placement, Placement::Before(_) | Placement::End) {
            if let GroupNode::Group { tabs, .. } = &mut next.nodes[i] {
                let pos = tabs
                    .iter()
                    .position(|&t| placement == Placement::Before(t))
                    .unwrap_or(tabs.len());
                tabs.insert(pos, id);
            }
        } else {
            let vertical = matches!(placement, Placement::Left | Placement::Right);
            next.nodes.insert(
                i,
                GroupNode::Split {
                    vertical,
                    ratio: 50,
                },
            );
            let offset = if matches!(placement, Placement::Left | Placement::Above) {
                1
            } else {
                2
            };
            next.nodes.insert(
                i + offset,
                GroupNode::Group {
                    tabs: vec![id],
                    selected: id,
                },
            );
        }
        next.select(id);
        if !next.valid() {
            return false;
        }
        *self = next;
        true
    }
    pub fn merge(&mut self) {
        if let Some(selected) = self.active {
            self.nodes = vec![GroupNode::Group {
                tabs: self.ids().collect(),
                selected,
            }];
        }
    }
    pub fn ratio(&mut self, index: usize, percent: u8) {
        if let Some(GroupNode::Split { ratio, .. }) = self.nodes.get_mut(index) {
            *ratio = percent.clamp(10, 90);
        }
    }
    fn valid(&self) -> bool {
        let d = &self.docks;
        if self.version != 2
            || self.tabs.len() > 256
            || self.nodes.len() > 511
            || ![d.left_width, d.right_width, d.bottom_height]
                .iter()
                .all(|n| (64.0..=4096.).contains(n))
            || !(0.1..=0.9).contains(&d.outline_fraction)
        {
            return false;
        }
        if self.tabs.is_empty() {
            return self.nodes.is_empty() && self.active.is_none();
        }
        let mut seen = BTreeSet::new();
        let mut found = false;
        let mut depths = vec![0];
        for node in &self.nodes {
            let Some(depth) = depths.pop() else {
                return false;
            };
            if depth > 16 {
                return false;
            }
            match node {
                GroupNode::Split { ratio, .. } => {
                    if !(10..=90).contains(ratio) {
                        return false;
                    }
                    depths.extend([depth + 1; 2]);
                }
                GroupNode::Group { tabs, selected } => {
                    if !tabs.contains(selected) {
                        return false;
                    }
                    found |= self.active == Some(*selected);
                    for &t in tabs {
                        let Some(tab) = self.info(t) else {
                            return false;
                        };
                        if t == 0
                            || !seen.insert(t)
                            || tab.profile.is_empty()
                            || tab.profile.len() > 512
                            || tab.profile.chars().any(char::is_control)
                            || tab.title.clone().is_some_and(|v| valid_title(v).is_err())
                        {
                            return false;
                        }
                    }
                }
            }
        }
        depths.is_empty() && found && seen.len() == self.tabs.len()
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if !self.valid() {
            return Err(bad());
        }
        let text = toml::to_string(self).map_err(|_| bad())?;
        if text.len() > LIMIT {
            return Err(bad());
        }
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        file.write_all(text.as_bytes())?;
        file.as_file().sync_all()?;
        file.persist(path).map_err(|e| e.error)?;
        Ok(())
    }
    pub fn load(path: &Path) -> io::Result<Option<Self>> {
        match fs::symlink_metadata(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Ok(m) if m.is_file() && m.len() <= LIMIT as u64 => (),
            _ => return Err(bad()),
        }
        let mut text = String::new();
        fs::File::open(path)?
            .take(LIMIT as u64 + 1)
            .read_to_string(&mut text)?;
        if text.len() > LIMIT {
            return Err(bad());
        }
        let layout: Self = toml::from_str(&text).map_err(|_| bad())?;
        if !layout.valid() {
            return Err(bad());
        }
        Ok(Some(layout))
    }
    pub fn migrate(old: &WorkbenchLayout, sessions: &SessionManager) -> io::Result<Self> {
        let mut layout = Self::default();
        let mut stack = vec![old.root.as_ref().ok_or_else(bad)?];
        layout.active = old.active_tab.map(|t| t.get());
        while let Some(node) = stack.pop() {
            match node {
                PaneNode::Leaf { tab, .. } => layout.nodes.push(GroupNode::Group {
                    tabs: vec![tab.get()],
                    selected: tab.get(),
                }),
                PaneNode::Split {
                    direction,
                    ratio_percent,
                    first,
                    second,
                    ..
                } => {
                    layout.nodes.push(GroupNode::Split {
                        vertical: *direction == Direction::Vertical,
                        ratio: *ratio_percent,
                    });
                    stack.extend([second.as_ref(), first.as_ref()]);
                }
            }
        }
        let i = layout
            .group(layout.active.ok_or_else(bad)?)
            .ok_or_else(bad)?;
        for tab in old.tabs() {
            let name = sessions.get(tab.session()).map_err(|_| bad())?.name();
            let id = tab.id().get();
            layout.tabs.insert(
                id.to_string(),
                TabInfo {
                    profile: format!("name/{name}"),
                    title: (name != tab.title()).then(|| tab.title().to_owned()),
                    color: tab.color(),
                },
            );
            if layout.group(id).is_none() {
                if let GroupNode::Group { tabs, .. } = &mut layout.nodes[i] {
                    tabs.push(id)
                }
            }
        }
        if !layout.valid() {
            return Err(bad());
        }
        Ok(layout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn three_groups_reorder_and_restore_without_lost_instances() {
        let mut g = Groups::default();
        for id in 1..=5 {
            assert!(g.insert(id, "name/local".into()));
        }
        assert!(g.relocate(5, 1, Placement::Below));
        assert!(g.relocate(4, 1, Placement::Right));
        assert!(g.relocate(3, 1, Placement::Before(1)));
        assert_eq!(g.peers(2), &[3, 1, 2]);
        assert!(g.relocate(1, 4, Placement::End));
        assert_eq!(g.peers(4), &[4, 1]);
        g.color(1, Some([1, 2, 3]));
        g.rename(1, "new".into());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("layout.toml");
        g.save(&path).unwrap();
        assert_eq!(Groups::load(&path).unwrap().unwrap(), g);
        for id in [1, 2, 3, 4, 5] {
            g.close(id);
            assert!(g.valid());
        }
        assert!(g.active().is_none());
    }
    #[test]
    fn malformed_trees_cannot_be_restored() {
        let mut g = Groups::default();
        g.insert(1, "name/local".into());
        g.nodes.push(g.nodes[0].clone());
        assert!(!g.valid());
        g.nodes.insert(
            0,
            GroupNode::Split {
                ratio: 50,
                vertical: true,
            },
        );
        assert!(!g.valid());
    }
}
