use super::{Direction, PaneId, PaneNode, TabId, WorkbenchLayout};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaneArea {
    pub pane: PaneId,
    pub tab: TabId,
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

impl WorkbenchLayout {
    /// A vertical separator creates left/right panes. A horizontal separator
    /// creates top/bottom panes. On tiny screens keep the focused pane usable.
    pub fn areas(&self, width: u16, height: u16) -> Vec<PaneArea> {
        let mut areas = Vec::new();
        if let Some(root) = &self.root {
            root.place(0, 0, width, height, &mut areas);
            if areas.iter().any(|area| area.width < 8 || area.height < 2) {
                areas.retain(|area| Some(area.pane) == self.active_pane);
                let active = &mut areas[0];
                active.x = 0;
                active.y = 0;
                active.width = width;
                active.height = height;
            }
        }
        areas
    }

    pub fn adjust_active_split(&mut self, delta: i8) {
        if let (Some(root), Some(active)) = (&mut self.root, self.active_pane) {
            root.adjust(active, delta);
        }
    }
}

impl PaneNode {
    fn place(&self, x: u16, y: u16, width: u16, height: u16, areas: &mut Vec<PaneArea>) {
        let divide = |length: u16, ratio: u8| (u32::from(length) * u32::from(ratio) / 100) as u16;
        match *self {
            Self::Leaf { id, tab } => areas.push(PaneArea {
                pane: id,
                tab,
                x,
                y,
                width,
                height,
            }),
            Self::Split {
                direction,
                ratio_percent,
                ref first,
                ref second,
                ..
            } => match direction {
                Direction::Vertical => {
                    let left = divide(width, ratio_percent);
                    first.place(x, y, left, height, areas);
                    second.place(x + left, y, width - left, height, areas);
                }
                Direction::Horizontal => {
                    let top = divide(height, ratio_percent);
                    first.place(x, y, width, top, areas);
                    second.place(x, y + top, width, height - top, areas);
                }
            },
        }
    }

    fn adjust(&mut self, pane: PaneId, delta: i8) {
        if let Self::Split {
            ratio_percent,
            first,
            second,
            ..
        } = self
        {
            let focused = |item: &Self| matches!(item, Self::Leaf { id, .. } if *id == pane);
            if focused(first) || focused(second) {
                *ratio_percent = ratio_percent.saturating_add_signed(delta).clamp(10, 90);
            } else {
                first.adjust(pane, delta);
                second.adjust(pane, delta);
            }
        }
    }
}
