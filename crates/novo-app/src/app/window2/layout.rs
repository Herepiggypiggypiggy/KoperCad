//! Layout memory per workspace: where each docked and floating window was, saved
//! as JSON text (so it can sit in the app settings), reset with one command and
//! recovered when the screen got smaller since it was saved.

use super::class::{DockSide, Workspace};
use super::rules;
use eframe::egui::{Rect, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One window's remembered place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(in crate::app) struct Placement {
    /// Docked side, or `None` for floating.
    pub dock: Option<DockSide>,
    /// Folded to an icon strip (docked only).
    pub folded: bool,
    /// Top-left and size of a floating window, in points.
    pub pos: [f32; 2],
    pub size: [f32; 2],
}

impl Placement {
    pub(in crate::app) fn floating(rect: Rect) -> Self {
        Self {
            dock: None,
            folded: false,
            pos: [rect.min.x, rect.min.y],
            size: [rect.width(), rect.height()],
        }
    }

    pub(in crate::app) fn docked(side: DockSide, extent: f32) -> Self {
        let size = match side {
            DockSide::Bottom => [0.0, extent],
            _ => [extent, 0.0],
        };
        Self {
            dock: Some(side),
            folded: false,
            pos: [0.0, 0.0],
            size,
        }
    }
}

/// The saved layouts: workspace, then window name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(in crate::app) struct LayoutBook {
    /// The screen size the layouts were saved at.
    pub saved_for: [f32; 2],
    pub spaces: BTreeMap<Workspace, BTreeMap<String, Placement>>,
}

impl LayoutBook {
    pub(in crate::app) fn get(&self, space: Workspace, name: &str) -> Option<&Placement> {
        self.spaces.get(&space)?.get(name)
    }

    pub(in crate::app) fn set(&mut self, space: Workspace, name: &str, place: Placement) {
        self.spaces
            .entry(space)
            .or_default()
            .insert(name.to_string(), place);
    }

    /// Forget one window (it opens at its default again).
    pub(in crate::app) fn forget(&mut self, space: Workspace, name: &str) {
        if let Some(m) = self.spaces.get_mut(&space) {
            m.remove(name);
        }
    }

    /// Reset layout: forget the workspace's windows, or all of them.
    pub(in crate::app) fn reset(&mut self, space: Option<Workspace>) {
        match space {
            Some(s) => {
                self.spaces.remove(&s);
            }
            None => self.spaces.clear(),
        }
    }

    /// Bring every remembered place back onto a screen of `screen` points: floating
    /// windows are moved and shrunk onto it, dock extents are limited so the
    /// canvas keeps its minimum. Returns how many placements changed.
    pub(in crate::app) fn recover(&mut self, screen: Vec2) -> usize {
        let screen_rect = Rect::from_min_size(pos2(0.0, 0.0), screen);
        let mut changed = 0;
        for places in self.spaces.values_mut() {
            for p in places.values_mut() {
                let before = p.clone();
                match p.dock {
                    None => {
                        let r = Rect::from_min_size(
                            pos2(p.pos[0], p.pos[1]),
                            vec2(p.size[0], p.size[1]),
                        );
                        let k = rules::keep_on_screen(r, screen_rect);
                        p.pos = [k.min.x, k.min.y];
                        p.size = [k.width(), k.height()];
                    }
                    Some(DockSide::Bottom) => {
                        let most = (screen.y - rules::CANVAS_MIN.y).max(rules::STRIP);
                        p.size[1] = p.size[1].min(most);
                    }
                    Some(_) => {
                        let most = (screen.x - rules::CANVAS_MIN.x).max(rules::STRIP);
                        p.size[0] = p.size[0].min(most);
                    }
                }
                if *p != before {
                    changed += 1;
                }
            }
        }
        self.saved_for = [screen.x, screen.y];
        changed
    }

    /// Whether the screen is smaller than the one the layout was saved for.
    pub(in crate::app) fn screen_shrank(&self, screen: Vec2) -> bool {
        screen.x < self.saved_for[0] - 0.5 || screen.y < self.saved_for[1] - 0.5
    }

    pub(in crate::app) fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Read saved text; anything unreadable gives an empty book (a bad settings
    /// file never stops the app).
    pub(in crate::app) fn from_json(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(pos2(x, y), vec2(w, h))
    }

    #[test]
    fn layouts_are_per_workspace() {
        let mut b = LayoutBook::default();
        b.set(
            Workspace::Cabinet,
            "heat",
            Placement::floating(rect(10.0, 10.0, 300.0, 200.0)),
        );
        assert!(b.get(Workspace::Cabinet, "heat").is_some());
        assert!(b.get(Workspace::View3d, "heat").is_none());
    }

    #[test]
    fn json_round_trip_and_bad_text() {
        let mut b = LayoutBook {
            saved_for: [1920.0, 1080.0],
            ..Default::default()
        };
        b.set(
            Workspace::Schematic,
            "inspector",
            Placement::docked(DockSide::Right, 320.0),
        );
        assert_eq!(LayoutBook::from_json(&b.to_json()), b);
        assert_eq!(LayoutBook::from_json("not json"), LayoutBook::default());
    }

    #[test]
    fn reset_one_or_all() {
        let mut b = LayoutBook::default();
        b.set(
            Workspace::Cabinet,
            "a",
            Placement::docked(DockSide::Left, 300.0),
        );
        b.set(
            Workspace::View3d,
            "a",
            Placement::docked(DockSide::Left, 300.0),
        );
        b.reset(Some(Workspace::Cabinet));
        assert!(b.get(Workspace::Cabinet, "a").is_none());
        assert!(b.get(Workspace::View3d, "a").is_some());
        b.reset(None);
        assert!(b.spaces.is_empty());
    }

    #[test]
    fn smaller_screen_recovers_everything() {
        let mut b = LayoutBook {
            saved_for: [1920.0, 1080.0],
            ..Default::default()
        };
        b.set(
            Workspace::Cabinet,
            "heat",
            Placement::floating(rect(1500.0, 900.0, 400.0, 300.0)),
        );
        b.set(
            Workspace::Cabinet,
            "tree",
            Placement::docked(DockSide::Left, 900.0),
        );
        b.set(
            Workspace::Cabinet,
            "problems",
            Placement::docked(DockSide::Bottom, 700.0),
        );
        let screen = vec2(1366.0, 768.0);
        assert!(b.screen_shrank(screen));
        assert_eq!(b.recover(screen), 3);
        let h = b.get(Workspace::Cabinet, "heat").unwrap();
        let r = rect(h.pos[0], h.pos[1], h.size[0], h.size[1]);
        assert!(Rect::from_min_size(pos2(0.0, 0.0), screen).contains_rect(r));
        assert!(b.get(Workspace::Cabinet, "tree").unwrap().size[0] <= 1366.0 - rules::CANVAS_MIN.x);
        assert!(
            b.get(Workspace::Cabinet, "problems").unwrap().size[1] <= 768.0 - rules::CANVAS_MIN.y
        );
        assert!(!b.screen_shrank(screen));
        assert_eq!(b.recover(screen), 0);
    }
}
