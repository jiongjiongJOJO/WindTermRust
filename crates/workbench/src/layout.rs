use std::collections::BTreeMap;

use windterm_session::SessionId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TabId(u64);

impl TabId {
    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PaneId(u64);

impl PaneId {
    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tab {
    id: TabId,
    session: SessionId,
    title: String,
    color: Option<[u8; 3]>,
}

impl Tab {
    pub fn id(&self) -> TabId {
        self.id
    }

    pub fn session(&self) -> SessionId {
        self.session
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn color(&self) -> Option<[u8; 3]> {
        self.color
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutError {
    EmptyTitle,
    InvalidTitle,
    DuplicateSession,
    NotFound,
    CannotCloseLastTab,
}

impl std::fmt::Display for LayoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::EmptyTitle => "tab title is empty",
            Self::InvalidTitle => "tab title contains a control character or is too long",
            Self::DuplicateSession => "session is already open in a tab",
            Self::NotFound => "layout item not found",
            Self::CannotCloseLastTab => "the last tab cannot be closed",
        })
    }
}

impl std::error::Error for LayoutError {}

#[derive(Clone, Debug, PartialEq, Eq)]
enum PaneNode {
    Leaf { id: PaneId, tab: TabId },
    Split {
        id: PaneId,
        direction: Direction,
        ratio_percent: u8,
        first: Box<PaneNode>,
        second: Box<PaneNode>,
    },
}

impl PaneNode {
    fn leaves(&self, output: &mut Vec<(PaneId, TabId)>) {
        match self {
            Self::Leaf { id, tab } => output.push((*id, *tab)),
            Self::Split { first, second, .. } => {
                first.leaves(output);
                second.leaves(output);
            }
        }
    }

    /// Remove a tab and collapse the split branch that contained it. The
    /// remaining branch keeps its pane identity and terminal assignment.
    fn remove_tab(&mut self, tab: TabId) -> bool {
        match self {
            Self::Leaf { tab: current, .. } => *current == tab,
            Self::Split { first, second, .. } => {
                if first.remove_tab(tab) {
                    *self = (**second).clone();
                    true
                } else if second.remove_tab(tab) {
                    *self = (**first).clone();
                    true
                } else {
                    false
                }
            }
        }
    }

    fn replace_tab(&mut self, pane: PaneId, tab: TabId) -> bool {
        match self {
            Self::Leaf { id, tab: current } if *id == pane => {
                *current = tab;
                true
            }
            Self::Split { first, second, .. } => {
                first.replace_tab(pane, tab) || second.replace_tab(pane, tab)
            }
            _ => false,
        }
    }

    fn split(&mut self, pane: PaneId, direction: Direction, tab: TabId, id: PaneId) -> bool {
        let Self::Leaf {
            id: current,
            tab: old_tab,
        } = self
        else {
            if let Self::Split { first, second, .. } = self {
                return first.split(pane, direction, tab, id)
                    || second.split(pane, direction, tab, id);
            }
            return false;
        };
        if *current != pane {
            return false;
        }
        let old = Self::Leaf {
            id: *current,
            tab: *old_tab,
        };
        let next = Self::Leaf { id, tab };
        *self = Self::Split {
            id: *current,
            direction,
            ratio_percent: 50,
            first: Box::new(old),
            second: Box::new(next),
        };
        true
    }

    fn set_ratio(&mut self, pane: PaneId, ratio_percent: u8) -> bool {
        match self {
            Self::Split {
                id,
                ratio_percent: current,
                ..
            } if *id == pane => {
                *current = ratio_percent.clamp(10, 90);
                true
            }
            Self::Split { first, second, .. } => {
                first.set_ratio(pane, ratio_percent) || second.set_ratio(pane, ratio_percent)
            }
            Self::Leaf { .. } => false,
        }
    }

    fn split_info(&self, output: &mut Vec<(PaneId, Direction, u8)>) {
        if let Self::Split {
            id,
            direction,
            ratio_percent,
            first,
            second,
        } = self
        {
            output.push((*id, *direction, *ratio_percent));
            first.split_info(output);
            second.split_info(output);
        }
    }
}

/// Tabs and their pane tree.  A session can be displayed in one tab only, and
/// a split creates a second pane without copying terminal state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorkbenchLayout {
    tabs: BTreeMap<TabId, Tab>,
    root: Option<PaneNode>,
    active_tab: Option<TabId>,
    active_pane: Option<PaneId>,
    next_tab: u64,
    next_pane: u64,
}

impl WorkbenchLayout {
    pub fn tabs(&self) -> impl ExactSizeIterator<Item = &Tab> {
        self.tabs.values()
    }

    pub fn tab(&self, id: TabId) -> Option<&Tab> {
        self.tabs.get(&id)
    }

    pub fn active_tab(&self) -> Option<TabId> {
        self.active_tab
    }

    pub fn active_pane(&self) -> Option<PaneId> {
        self.active_pane
    }

    pub fn panes(&self) -> Vec<(PaneId, TabId)> {
        let mut result = Vec::new();
        if let Some(root) = &self.root {
            root.leaves(&mut result);
        }
        result
    }

    pub fn splits(&self) -> Vec<(PaneId, Direction, u8)> {
        let mut result = Vec::new();
        if let Some(root) = &self.root {
            root.split_info(&mut result);
        }
        result
    }

    pub fn open_tab(
        &mut self,
        session: SessionId,
        title: impl Into<String>,
    ) -> Result<TabId, LayoutError> {
        if self.tabs.values().any(|tab| tab.session == session) {
            return Err(LayoutError::DuplicateSession);
        }
        let title = valid_title(title.into())?;
        self.next_tab = self.next_tab.checked_add(1).ok_or(LayoutError::NotFound)?;
        self.next_pane = if self.root.is_none() {
            self.next_pane.checked_add(1).ok_or(LayoutError::NotFound)?
        } else {
            self.next_pane
        };
        let tab = Tab {
            id: TabId(self.next_tab),
            session,
            title,
            color: None,
        };
        let tab_id = tab.id;
        self.tabs.insert(tab_id, tab);
        if let Some(pane) = self.active_pane {
            self.root
                .as_mut()
                .expect("active pane implies a root")
                .replace_tab(pane, tab_id);
        } else {
            let pane = PaneId(self.next_pane);
            self.root = Some(PaneNode::Leaf { id: pane, tab: tab_id });
            self.active_pane = Some(pane);
        }
        self.active_tab = Some(tab_id);
        Ok(tab_id)
    }

    pub fn set_tab_color(&mut self, tab: TabId, color: Option<[u8; 3]>) -> Result<(), LayoutError> {
        self.tabs.get_mut(&tab).ok_or(LayoutError::NotFound)?.color = color;
        Ok(())
    }

    pub fn activate_tab(&mut self, tab: TabId) -> Result<(), LayoutError> {
        if !self.tabs.contains_key(&tab) {
            return Err(LayoutError::NotFound);
        }
        self.active_tab = Some(tab);
        if let Some((pane, _)) = self.panes().into_iter().find(|(_, current)| *current == tab) {
            self.active_pane = Some(pane);
        } else if let Some(pane) = self.active_pane {
            self.root
                .as_mut()
                .ok_or(LayoutError::NotFound)?
                .replace_tab(pane, tab);
        }
        Ok(())
    }

    pub fn split_active(
        &mut self,
        direction: Direction,
        tab: TabId,
    ) -> Result<PaneId, LayoutError> {
        if !self.tabs.contains_key(&tab) || self.panes().iter().any(|(_, current)| *current == tab) {
            return Err(LayoutError::NotFound);
        }
        let pane = self.active_pane.ok_or(LayoutError::NotFound)?;
        self.next_pane = self.next_pane.checked_add(1).ok_or(LayoutError::NotFound)?;
        let new_pane = PaneId(self.next_pane);
        let root = self.root.as_mut().ok_or(LayoutError::NotFound)?;
        if !root.split(pane, direction, tab, new_pane) {
            return Err(LayoutError::NotFound);
        }
        self.active_pane = Some(new_pane);
        self.active_tab = Some(tab);
        Ok(new_pane)
    }

    pub fn activate_pane(&mut self, pane: PaneId) -> Result<(), LayoutError> {
        let tab = self
            .panes()
            .into_iter()
            .find_map(|(id, tab)| (id == pane).then_some(tab))
            .ok_or(LayoutError::NotFound)?;
        self.active_pane = Some(pane);
        self.active_tab = Some(tab);
        Ok(())
    }

    pub fn set_split_ratio(&mut self, pane: PaneId, ratio_percent: u8) -> Result<(), LayoutError> {
        if self
            .root
            .as_mut()
            .is_some_and(|root| root.set_ratio(pane, ratio_percent))
        {
            Ok(())
        } else {
            Err(LayoutError::NotFound)
        }
    }

    pub fn close_tab(&mut self, tab: TabId) -> Result<(), LayoutError> {
        if self.tabs.len() == 1 {
            return Err(LayoutError::CannotCloseLastTab);
        }
        if self.tabs.remove(&tab).is_none() {
            return Err(LayoutError::NotFound);
        }
        let replacement = self.tabs.keys().copied().next().ok_or(LayoutError::NotFound)?;
        if self.active_tab == Some(tab) {
            self.active_tab = Some(replacement);
        }
        if let Some(root) = self.root.as_mut() {
            if matches!(root, PaneNode::Leaf { tab: current, .. } if *current == tab) {
                if let PaneNode::Leaf { tab: current, .. } = root {
                    *current = replacement;
                }
            } else {
                root.remove_tab(tab);
            }
        }
        if self.root.is_none() {
            self.next_pane = self.next_pane.checked_add(1).ok_or(LayoutError::NotFound)?;
            let pane = PaneId(self.next_pane);
            self.root = Some(PaneNode::Leaf { id: pane, tab: replacement });
            self.active_pane = Some(pane);
        } else if !self
            .panes()
            .iter()
            .any(|(pane, _)| Some(*pane) == self.active_pane)
        {
            if let Some((pane, _)) = self
                .panes()
                .into_iter()
                .find(|(_, current)| Some(*current) == self.active_tab)
            {
                self.active_pane = Some(pane);
            }
        }
        Ok(())
    }
}

fn valid_title(title: String) -> Result<String, LayoutError> {
    if title.is_empty() {
        return Err(LayoutError::EmptyTitle);
    }
    if title.chars().count() > 80 || title.chars().any(char::is_control) || title.trim() != title {
        return Err(LayoutError::InvalidTitle);
    }
    Ok(title)
}

