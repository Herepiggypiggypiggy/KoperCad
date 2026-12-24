//! The pure geometry of a split work area: a binary tree of panes, where the
//! dividers are, and where a dragged view would land.

use eframe::egui::{Pos2, Rect, pos2, vec2};
use serde::{Deserialize, Serialize};

/// The most panes on screen at once.
pub(crate) const MAX_PANES: usize = 4;
/// The width of the line between two panes, in points.
pub(crate) const DIVIDER: f32 = 6.0;
/// A pane is not made narrower or lower than this by dragging a divider.
pub(crate) const MIN_PANE: f32 = 140.0;

pub(crate) type PaneId = u32;

/// How a split divides its area.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Axis {
    /// Two columns, the first on the left.
    Columns,
    /// Two rows, the first on top.
    Rows,
}

/// Where a view is dropped on a pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Zone {
    Left,
    Right,
    Top,
    Bottom,
    /// The middle: the pane shows the dragged view instead of its own.
    Replace,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Node {
    Leaf(PaneId),
    Split {
        axis: Axis,
        /// The first child's share of the room, 0 to 1.
        ratio: f32,
        first: Box<Node>,
        second: Box<Node>,
    },
}

/// A divider as drawn: its bar, the area it splits and the path to its node.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Divider {
    pub(crate) bar: Rect,
    pub(crate) area: Rect,
    pub(crate) axis: Axis,
    pub(crate) path: Vec<bool>,
}

impl Node {
    pub(crate) fn panes(&self) -> Vec<PaneId> {
        match self {
            Node::Leaf(id) => vec![*id],
            Node::Split { first, second, .. } => {
                let mut ids = first.panes();
                ids.extend(second.panes());
                ids
            }
        }
    }

    /// Splits the pane `at`, putting `new` on the `zone` side of it.
    pub(crate) fn split(&mut self, at: PaneId, zone: Zone, new: PaneId) -> bool {
        match self {
            Node::Leaf(id) if *id == at => {
                let (axis, new_first) = match zone {
                    Zone::Left => (Axis::Columns, true),
                    Zone::Right => (Axis::Columns, false),
                    Zone::Top => (Axis::Rows, true),
                    Zone::Bottom => (Axis::Rows, false),
                    Zone::Replace => return false,
                };
                let (a, b) = if new_first { (new, at) } else { (at, new) };
                *self = Node::Split {
                    axis,
                    ratio: 0.5,
                    first: Box::new(Node::Leaf(a)),
                    second: Box::new(Node::Leaf(b)),
                };
                true
            }
            Node::Leaf(_) => false,
            Node::Split { first, second, .. } => {
                first.split(at, zone, new) || second.split(at, zone, new)
            }
        }
    }

    /// Removes a pane; its sibling takes the room. The last pane stays.
    pub(crate) fn close(&mut self, pane: PaneId) -> bool {
        let Node::Split { first, second, .. } = self else {
            return false;
        };
        if **first == Node::Leaf(pane) {
            *self = (**second).clone();
            true
        } else if **second == Node::Leaf(pane) {
            *self = (**first).clone();
            true
        } else {
            first.close(pane) || second.close(pane)
        }
    }

    /// Sets the share of the split at `path` (`false` is the first child).
    pub(crate) fn set_ratio(&mut self, path: &[bool], value: f32) {
        if let Node::Split {
            ratio,
            first,
            second,
            ..
        } = self
        {
            match path.split_first() {
                None => *ratio = value.clamp(0.05, 0.95),
                Some((false, rest)) => first.set_ratio(rest, value),
                Some((true, rest)) => second.set_ratio(rest, value),
            }
        }
    }

    /// Where every pane and divider goes inside `area`.
    pub(crate) fn place(&self, area: Rect) -> (Vec<(PaneId, Rect)>, Vec<Divider>) {
        let mut panes = Vec::new();
        let mut dividers = Vec::new();
        self.place_into(area, &mut Vec::new(), &mut panes, &mut dividers);
        (panes, dividers)
    }

    fn place_into(
        &self,
        area: Rect,
        path: &mut Vec<bool>,
        panes: &mut Vec<(PaneId, Rect)>,
        dividers: &mut Vec<Divider>,
    ) {
        match self {
            Node::Leaf(id) => panes.push((*id, area)),
            Node::Split {
                axis,
                ratio,
                first,
                second,
            } => {
                let (a, bar, b) = cut(area, *axis, *ratio);
                dividers.push(Divider {
                    bar,
                    area,
                    axis: *axis,
                    path: path.clone(),
                });
                path.push(false);
                first.place_into(a, path, panes, dividers);
                path.pop();
                path.push(true);
                second.place_into(b, path, panes, dividers);
                path.pop();
            }
        }
    }
}

fn cut(area: Rect, axis: Axis, ratio: f32) -> (Rect, Rect, Rect) {
    let length = match axis {
        Axis::Columns => area.width(),
        Axis::Rows => area.height(),
    };
    let room = (length - DIVIDER).max(0.0);
    let least = MIN_PANE.min(room / 2.0);
    let a = (room * ratio).clamp(least, room - least).round();
    match axis {
        Axis::Columns => {
            let x = area.left() + a;
            (
                Rect::from_min_max(area.min, pos2(x, area.bottom())),
                Rect::from_min_size(pos2(x, area.top()), vec2(DIVIDER, area.height())),
                Rect::from_min_max(pos2(x + DIVIDER, area.top()), area.max),
            )
        }
        Axis::Rows => {
            let y = area.top() + a;
            (
                Rect::from_min_max(area.min, pos2(area.right(), y)),
                Rect::from_min_size(pos2(area.left(), y), vec2(area.width(), DIVIDER)),
                Rect::from_min_max(pos2(area.left(), y + DIVIDER), area.max),
            )
        }
    }
}

/// The zone of `rect` under `at`: the middle replaces, else the nearest edge.
pub(crate) fn zone_at(rect: Rect, at: Pos2) -> Zone {
    let x = ((at.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
    let y = ((at.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
    if (0.33..=0.67).contains(&x) && (0.33..=0.67).contains(&y) {
        return Zone::Replace;
    }
    let edges = [
        (x, Zone::Left),
        (1.0 - x, Zone::Right),
        (y, Zone::Top),
        (1.0 - y, Zone::Bottom),
    ];
    edges
        .into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(Zone::Right, |e| e.1)
}

/// The part of `rect` a drop on `zone` would give the dragged view.
pub(crate) fn zone_rect(rect: Rect, zone: Zone) -> Rect {
    let c = rect.center();
    match zone {
        Zone::Left => Rect::from_min_max(rect.min, pos2(c.x, rect.bottom())),
        Zone::Right => Rect::from_min_max(pos2(c.x, rect.top()), rect.max),
        Zone::Top => Rect::from_min_max(rect.min, pos2(rect.right(), c.y)),
        Zone::Bottom => Rect::from_min_max(pos2(rect.left(), c.y), rect.max),
        Zone::Replace => rect,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area() -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(1006.0, 606.0))
    }

    #[test]
    fn a_split_puts_the_new_pane_on_the_side_it_was_dropped() {
        for (zone, new_is_first, axis) in [
            (Zone::Left, true, Axis::Columns),
            (Zone::Right, false, Axis::Columns),
            (Zone::Top, true, Axis::Rows),
            (Zone::Bottom, false, Axis::Rows),
        ] {
            let mut tree = Node::Leaf(1);
            assert!(tree.split(1, zone, 2));
            assert_eq!(
                tree.panes(),
                if new_is_first { vec![2, 1] } else { vec![1, 2] }
            );
            assert!(matches!(tree, Node::Split { axis: a, .. } if a == axis));
        }
    }

    #[test]
    fn closing_a_pane_gives_its_sibling_the_room_and_the_last_stays() {
        let mut tree = Node::Leaf(1);
        tree.split(1, Zone::Right, 2);
        tree.split(2, Zone::Bottom, 3);
        assert!(tree.close(2));
        assert_eq!(tree.panes(), vec![1, 3]);
        assert!(tree.close(1));
        assert_eq!(tree, Node::Leaf(3));
        assert!(!tree.close(3));
    }

    #[test]
    fn panes_and_dividers_fill_the_area_without_overlap() {
        let mut tree = Node::Leaf(1);
        tree.split(1, Zone::Right, 2);
        tree.split(2, Zone::Bottom, 3);
        let (panes, dividers) = tree.place(area());
        assert_eq!(dividers.len(), 2);
        assert_eq!(panes[0].1.width(), 500.0);
        assert_eq!(panes[1].1.height(), 300.0);
        for (i, (_, a)) in panes.iter().enumerate() {
            for (_, b) in &panes[i + 1..] {
                assert!(!a.shrink(0.5).intersects(b.shrink(0.5)));
            }
        }
    }

    #[test]
    fn a_divider_cannot_squeeze_a_pane_away() {
        let mut tree = Node::Leaf(1);
        tree.split(1, Zone::Right, 2);
        tree.set_ratio(&[], 0.0);
        let (panes, _) = tree.place(area());
        assert_eq!(panes[0].1.width(), MIN_PANE);
    }

    #[test]
    fn the_middle_replaces_and_the_edges_split() {
        let r = area();
        assert_eq!(zone_at(r, r.center()), Zone::Replace);
        assert_eq!(zone_at(r, pos2(10.0, 300.0)), Zone::Left);
        assert_eq!(zone_at(r, pos2(990.0, 300.0)), Zone::Right);
        assert_eq!(zone_at(r, pos2(500.0, 10.0)), Zone::Top);
        assert_eq!(zone_at(r, pos2(500.0, 600.0)), Zone::Bottom);
    }
}
