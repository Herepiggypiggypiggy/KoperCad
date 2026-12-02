//! Part of the former single-file `widget.rs`; no behaviour change.

use super::*;

#[derive(Debug, Clone, Copy, Default)]
pub struct ViewOptions {
    /// Camera moves jump instead of easing (the app's reduced-motion setting).
    pub reduced_motion: bool,
}

/// A click on the view. `id` is `None` on empty space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Click {
    pub id: Option<ItemId>,
    pub modifiers: Modifiers,
    /// Alt + click: the deepest item (repeated clicks step back up).
    pub deepest: bool,
    /// The world point on the picked surface, mm; `None` on empty space.
    pub point: Option<glam::Vec3>,
    /// The pointer ray through the click, in the world.
    pub ray: Ray,
}

impl View3dOutput {
    pub(super) fn new(rect: Rect) -> Self {
        Self {
            rect,
            hover: None,
            clicked: None,
            marquee: None,
            context: None,
            double_clicked: None,
            plate_point: None,
            hover_ray: None,
            item_drag: None,
            camera_changed: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct View3dOutput {
    pub rect: Rect,
    pub hover: Option<ItemId>,
    pub clicked: Option<Click>,
    /// Items inside a finished marquee.
    pub marquee: Option<Vec<ItemId>>,
    /// A short right press: where, and the item under it. The host opens its
    /// context menu.
    pub context: Option<(Pos2, Option<ItemId>)>,
    /// A double click on an item (the view has already fitted it).
    pub double_clicked: Option<ItemId>,
    /// The 2D plate point (x, y down, mm) under the pointer.
    pub plate_point: Option<(f64, f64)>,
    /// The ray through the pointer while it is over the view, in the world.
    pub hover_ray: Option<Ray>,
    /// A drag that started on a device, rail or duct while
    /// [`View3d::drag_items`] is on: how far the pointer has moved on the
    /// plate since the press, and whether the button is still down.
    pub item_drag: Option<ItemDrag>,
    pub camera_changed: bool,
}

/// A device, rail or duct being dragged across the plate in the view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItemDrag {
    pub id: ItemId,
    /// The pointer's move since the press, on the plate plane (x right, y
    /// down, mm) or, for an item with a `drag_plane`, on that surface.
    pub delta: (f64, f64),
    /// The button was released this frame.
    pub done: bool,
}

/// View cube: size and distance from the top-right corner of the view, in points.
pub(super) const CUBE_SIZE: f32 = 88.0;
pub(super) const CUBE_MARGIN: f32 = 12.0;
/// The cube is left out of views smaller than this on either side.
pub(super) const CUBE_MIN_VIEW: f32 = 200.0;
/// One mouse wheel notch in egui's scroll points.
pub(super) const POINTS_PER_NOTCH: f32 = 50.0;
/// Time constant of the wheel zoom easing, in seconds.
pub(super) const WHEEL_SETTLE_S: f32 = 0.06;

pub(super) fn color(c: [u8; 4], alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        c[0],
        c[1],
        c[2],
        (c[3] as f32 * alpha.clamp(0.0, 1.0)) as u8,
    )
}

/// Whether a "?" (no part data) badge is drawn on `id`: on every device with
/// the Missing data layer, else only under the pointer or in the selection.
pub(crate) fn badge_shown(state: &ViewState, id: ItemId) -> bool {
    state.display.missing_marks || state.hover == Some(id) || state.selection.contains(&id)
}

/// A chip's 1 px line: copper when selected, steel blue when hovered, the
/// quiet border otherwise.
pub(super) fn chip_border(selected: bool, hovered: bool, look: &Look, alpha: f32) -> Color32 {
    let edge = if selected {
        look.selection.edge
    } else if hovered {
        look.hover.edge
    } else {
        return color(look.overlay.chip_border, alpha);
    };
    color3(edge, (alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
}

pub(super) fn color3(c: [u8; 3], alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], alpha)
}
