//! The four window classes and how a window declares itself.

use serde::{Deserialize, Serialize};

/// Where a docked panel sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(in crate::app) enum DockSide {
    Left,
    Right,
    Bottom,
}

/// The four classes of window. A window is exactly one of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::app) enum WindowClass {
    /// Inspector, project tree, simulation panels, problems, unplaced devices.
    /// Docks left, right or bottom; resized by its edge; tabs when several share
    /// a side; folds to an icon strip.
    Docked,
    /// Anything torn off a dock. Moves, resizes, snaps to edges, remembered per
    /// workspace and can be docked again.
    Floating,
    /// One decision. Centred; modal only when data would otherwise be lost.
    Dialog { modal: bool },
    /// A large full-focus task (settings, library manager, output centre,
    /// learning). Replaces the canvas area, with a back button.
    Centre,
}

impl WindowClass {
    /// Whether the class may be dragged to another place by the person.
    pub(in crate::app) fn movable(self) -> bool {
        matches!(self, WindowClass::Floating)
    }

    /// Whether the class draws over the canvas (and so must keep clear of the
    /// selection).
    pub(in crate::app) fn covers_canvas(self) -> bool {
        matches!(self, WindowClass::Floating | WindowClass::Dialog { .. })
    }

    /// Whether Esc closes it. A docked panel is never closed by Esc.
    pub(in crate::app) fn esc_closes(self) -> bool {
        !matches!(self, WindowClass::Docked)
    }

    /// Whether the class layout is saved in the workspace's layout memory.
    pub(in crate::app) fn remembered(self) -> bool {
        matches!(self, WindowClass::Docked | WindowClass::Floating)
    }
}

/// The workspaces a layout is kept for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub(in crate::app) enum Workspace {
    Schematic,
    Cabinet,
    View3d,
    Simulate,
    Reports,
}

impl Workspace {
    pub(in crate::app) const ALL: [Workspace; 5] = [
        Workspace::Schematic,
        Workspace::Cabinet,
        Workspace::View3d,
        Workspace::Simulate,
        Workspace::Reports,
    ];
}

/// What a window declares about itself. The framework owns everything else.
#[derive(Clone, Debug)]
pub(in crate::app) struct WindowSpec {
    /// Stable name, also the layout memory key.
    pub name: &'static str,
    pub title: &'static str,
    pub class: WindowClass,
    /// The icon glyph for the header (a phosphor constant), if any.
    pub icon: Option<&'static str>,
    /// The `?` text; every window has one (readiness criterion 8).
    pub help: &'static str,
    /// The smallest size at which the content does not clip: `[w, h]` in points.
    pub min_size: [f32; 2],
    /// The size it opens at.
    pub default_size: [f32; 2],
}

impl WindowSpec {
    pub(in crate::app) const fn new(
        name: &'static str,
        title: &'static str,
        class: WindowClass,
        help: &'static str,
    ) -> Self {
        Self {
            name,
            title,
            class,
            icon: None,
            help,
            min_size: [240.0, 160.0],
            default_size: [320.0, 360.0],
        }
    }

    pub(in crate::app) const fn icon(mut self, icon: &'static str) -> Self {
        self.icon = Some(icon);
        self
    }

    pub(in crate::app) const fn min(mut self, w: f32, h: f32) -> Self {
        self.min_size = [w, h];
        if self.default_size[0] < w {
            self.default_size[0] = w;
        }
        if self.default_size[1] < h {
            self.default_size[1] = h;
        }
        self
    }

    pub(in crate::app) const fn size(mut self, w: f32, h: f32) -> Self {
        self.default_size = [w, h];
        self
    }

    /// Problems with the declaration itself; empty when it follows the rules.
    pub(in crate::app) fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.name.is_empty() {
            out.push("no name".into());
        }
        if self.title.trim().is_empty() {
            out.push(format!("{}: no title", self.name));
        }
        if self.help.trim().is_empty() {
            out.push(format!("{}: no help text", self.name));
        }
        if self.default_size[0] < self.min_size[0] || self.default_size[1] < self.min_size[1] {
            out.push(format!("{}: opens smaller than its minimum", self.name));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classes_differ_in_behaviour() {
        assert!(WindowClass::Floating.movable());
        assert!(!WindowClass::Docked.movable());
        assert!(!WindowClass::Docked.esc_closes());
        assert!(WindowClass::Dialog { modal: false }.esc_closes());
        assert!(WindowClass::Centre.esc_closes());
        assert!(!WindowClass::Centre.covers_canvas());
        assert!(!WindowClass::Dialog { modal: true }.remembered());
    }

    #[test]
    fn spec_problems_are_found() {
        let ok = WindowSpec::new(
            "inspector",
            "Inspector",
            WindowClass::Docked,
            "Edits the selection",
        );
        assert!(ok.problems().is_empty());
        let bad = WindowSpec::new("x", " ", WindowClass::Floating, "");
        assert_eq!(bad.problems().len(), 2);
    }

    #[test]
    fn min_raises_the_opening_size() {
        let s = WindowSpec::new("a", "A", WindowClass::Floating, "h").min(500.0, 400.0);
        assert_eq!(s.default_size, [500.0, 400.0]);
        assert!(s.problems().is_empty());
    }
}
