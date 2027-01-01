use std::collections::BTreeMap;

use windterm_session::{Protocol, SessionId, SessionManager};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(u64);

impl NodeId {
    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeError {
    NotFound,
    InvalidName,
    DuplicateSession,
    CannotMoveRoot,
    CannotMoveIntoDescendant,
}

impl std::fmt::Display for TreeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NotFound => "session tree item not found",
            Self::InvalidName => "session tree name is invalid",
            Self::DuplicateSession => "session is already in the tree",
            Self::CannotMoveRoot => "the session tree root cannot be moved",
            Self::CannotMoveIntoDescendant => "a folder cannot be moved into itself",
        })
    }
}

impl std::error::Error for TreeError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeItem {
    id: NodeId,
    parent: Option<NodeId>,
    name: String,
    kind: TreeItemKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TreeItemKind {
    Folder,
    Session { id: SessionId, protocol: Protocol },
}

impl TreeItem {
    pub fn id(&self) -> NodeId {
        self.id
    }

    pub fn parent(&self) -> Option<NodeId> {
        self.parent
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn is_folder(&self) -> bool {
        matches!(self.kind, TreeItemKind::Folder)
    }

    pub fn session(&self) -> Option<SessionId> {
        match self.kind {
            TreeItemKind::Session { id, .. } => Some(id),
            TreeItemKind::Folder => None,
        }
    }

    pub fn protocol(&self) -> Option<Protocol> {
        match self.kind {
            TreeItemKind::Session { protocol, .. } => Some(protocol),
            TreeItemKind::Folder => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Node {
    item: TreeItem,
    children: Vec<NodeId>,
}

/// Ordered folder and session tree for the sidebar.  The tree owns only
/// references to sessions, so removing a tree item never closes a session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionTree {
    nodes: BTreeMap<NodeId, Node>,
    root: NodeId,
    next_id: u64,
}

impl Default for SessionTree {
    fn default() -> Self {
        let root = NodeId(1);
        let item = TreeItem {
            id: root,
            parent: None,
            name: "Sessions".into(),
            kind: TreeItemKind::Folder,
        };
        Self {
            nodes: BTreeMap::from([(
                root,
                Node {
                    item,
                    children: Vec::new(),
                },
            )]),
            root,
            next_id: root.0,
        }
    }
}

impl SessionTree {
    pub fn root(&self) -> NodeId {
        self.root
    }

    pub fn get(&self, id: NodeId) -> Option<&TreeItem> {
        self.nodes.get(&id).map(|node| &node.item)
    }

    pub fn children(&self, parent: NodeId) -> Result<Vec<&TreeItem>, TreeError> {
        let node = self.nodes.get(&parent).ok_or(TreeError::NotFound)?;
        Ok(node
            .children
            .iter()
            .filter_map(|id| self.nodes.get(id).map(|n| &n.item))
            .collect())
    }

    pub fn visible(&self) -> Vec<(usize, &TreeItem)> {
        let mut result = Vec::new();
        self.walk(self.root, 0, &mut result);
        result
    }

    fn walk<'a>(&'a self, id: NodeId, depth: usize, result: &mut Vec<(usize, &'a TreeItem)>) {
        let Some(node) = self.nodes.get(&id) else {
            return;
        };
        result.push((depth, &node.item));
        for child in &node.children {
            self.walk(*child, depth + 1, result);
        }
    }

    pub fn from_manager(manager: &SessionManager) -> Self {
        let mut tree = Self::default();
        for session in manager.iter() {
            // Manager names and protocols are already validated. A fresh tree
            // therefore cannot fail here, and ignoring an impossible error
            // keeps this conversion infallible for renderers.
            let _ =
                tree.insert_session(tree.root, session.id(), session.name(), session.protocol());
        }
        tree
    }

    pub fn create_folder(
        &mut self,
        parent: NodeId,
        name: impl Into<String>,
    ) -> Result<NodeId, TreeError> {
        self.ensure_folder(parent)?;
        let name = valid_name(name.into())?;
        self.add_node(parent, name, TreeItemKind::Folder)
    }

    pub fn insert_session(
        &mut self,
        parent: NodeId,
        session: SessionId,
        name: impl Into<String>,
        protocol: Protocol,
    ) -> Result<NodeId, TreeError> {
        self.ensure_folder(parent)?;
        if self
            .nodes
            .values()
            .any(|node| node.item.session() == Some(session))
        {
            return Err(TreeError::DuplicateSession);
        }
        let name = valid_name(name.into())?;
        self.add_node(
            parent,
            name,
            TreeItemKind::Session {
                id: session,
                protocol,
            },
        )
    }

    fn add_node(
        &mut self,
        parent: NodeId,
        name: String,
        kind: TreeItemKind,
    ) -> Result<NodeId, TreeError> {
        self.next_id = self.next_id.checked_add(1).ok_or(TreeError::NotFound)?;
        let id = NodeId(self.next_id);
        let item = TreeItem {
            id,
            parent: Some(parent),
            name,
            kind,
        };
        self.nodes.insert(
            id,
            Node {
                item,
                children: Vec::new(),
            },
        );
        self.nodes
            .get_mut(&parent)
            .ok_or(TreeError::NotFound)?
            .children
            .push(id);
        Ok(id)
    }

    pub fn rename(&mut self, id: NodeId, name: impl Into<String>) -> Result<(), TreeError> {
        let name = valid_name(name.into())?;
        self.nodes
            .get_mut(&id)
            .ok_or(TreeError::NotFound)?
            .item
            .name = name;
        Ok(())
    }

    pub fn move_item(&mut self, id: NodeId, parent: NodeId) -> Result<(), TreeError> {
        if id == self.root {
            return Err(TreeError::CannotMoveRoot);
        }
        self.ensure_folder(parent)?;
        if id == parent || self.is_descendant(parent, id) {
            return Err(TreeError::CannotMoveIntoDescendant);
        }
        let old_parent = self.nodes.get(&id).ok_or(TreeError::NotFound)?.item.parent;
        let old_parent = old_parent.ok_or(TreeError::CannotMoveRoot)?;
        if old_parent == parent {
            return Ok(());
        }
        self.nodes
            .get_mut(&old_parent)
            .ok_or(TreeError::NotFound)?
            .children
            .retain(|child| *child != id);
        self.nodes
            .get_mut(&parent)
            .ok_or(TreeError::NotFound)?
            .children
            .push(id);
        self.nodes
            .get_mut(&id)
            .ok_or(TreeError::NotFound)?
            .item
            .parent = Some(parent);
        Ok(())
    }

    fn is_descendant(&self, candidate: NodeId, ancestor: NodeId) -> bool {
        let mut current = self.nodes.get(&candidate).and_then(|node| node.item.parent);
        while let Some(id) = current {
            if id == ancestor {
                return true;
            }
            current = self.nodes.get(&id).and_then(|node| node.item.parent);
        }
        false
    }

    pub fn remove(&mut self, id: NodeId) -> Result<Vec<SessionId>, TreeError> {
        if id == self.root {
            return Err(TreeError::CannotMoveRoot);
        }
        let parent = self.nodes.get(&id).ok_or(TreeError::NotFound)?.item.parent;
        let parent = parent.ok_or(TreeError::CannotMoveRoot)?;
        self.nodes
            .get_mut(&parent)
            .ok_or(TreeError::NotFound)?
            .children
            .retain(|child| *child != id);
        let mut removed = Vec::new();
        self.remove_recursive(id, &mut removed);
        Ok(removed)
    }

    fn remove_recursive(&mut self, id: NodeId, removed: &mut Vec<SessionId>) {
        let Some(node) = self.nodes.remove(&id) else {
            return;
        };
        if let Some(session) = node.item.session() {
            removed.push(session);
        }
        for child in node.children {
            self.remove_recursive(child, removed);
        }
    }

    fn ensure_folder(&self, id: NodeId) -> Result<(), TreeError> {
        let node = self.nodes.get(&id).ok_or(TreeError::NotFound)?;
        if node.item.is_folder() {
            Ok(())
        } else {
            Err(TreeError::NotFound)
        }
    }
}

fn valid_name(name: String) -> Result<String, TreeError> {
    if name.is_empty()
        || name.trim() != name
        || name.chars().count() > 80
        || name.chars().any(char::is_control)
    {
        return Err(TreeError::InvalidName);
    }
    Ok(name)
}
