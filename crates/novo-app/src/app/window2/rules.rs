//! The rule book as pure geometry (no egui context needed, so it is tested
//! without a window). Rects are `egui::Rect` in screen points.

use super::class::DockSide;
use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};

/// The canvas never gets narrower or lower than this (plan 5.3, 1366 x 768).
pub(in crate::app) const CANVAS_MIN: Vec2 = vec2(480.0, 360.0);
/// A folded dock is an icon strip this wide.
pub(in crate::app) const STRIP: f32 = 36.0;
/// Gap kept between a floating panel and the screen edge or the selection.
pub(in crate::app) const GAP: f32 = 12.0;
/// Edge distance within which a floating panel snaps to the edge.
#[allow(dead_code)] // wired by the dock and dialog migrations
pub(in crate::app) const SNAP: f32 = 16.0;

/// Keep `rect` fully on `screen` (shrinking it first when it is larger).
pub(in crate::app) fn keep_on_screen(rect: Rect, screen: Rect) -> Rect {
    let size = vec2(
        rect.width().min(screen.width()),
        rect.height().min(screen.height()),
    );
    let x = rect.min.x.clamp(screen.min.x, screen.max.x - size.x);
    let y = rect.min.y.clamp(screen.min.y, screen.max.y - size.y);
    Rect::from_min_size(pos2(x, y), size)
}

/// Snap a floating rect to the screen edges when it is within [`SNAP`].
#[allow(dead_code)] // wired by the dock and dialog migrations
pub(in crate::app) fn snap_to_edges(rect: Rect, screen: Rect) -> Rect {
    let mut r = rect;
    let near = |a: f32, b: f32| (a - b).abs() <= SNAP;
    if near(r.min.x, screen.min.x + GAP) || near(r.min.x, screen.min.x) {
        r = r.translate(vec2(screen.min.x + GAP - r.min.x, 0.0));
    } else if near(r.max.x, screen.max.x - GAP) || near(r.max.x, screen.max.x) {
        r = r.translate(vec2(screen.max.x - GAP - r.max.x, 0.0));
    }
    if near(r.min.y, screen.min.y + GAP) || near(r.min.y, screen.min.y) {
        r = r.translate(vec2(0.0, screen.min.y + GAP - r.min.y));
    } else if near(r.max.y, screen.max.y - GAP) || near(r.max.y, screen.max.y) {
        r = r.translate(vec2(0.0, screen.max.y - GAP - r.max.y));
    }
    r
}

/// Never cover the current selection: when `rect` overlaps `selection`, move it
/// to the nearest side of the selection that fits on screen; when none fits it
/// stays where it was (the person's own placement wins over a hopeless case).
pub(in crate::app) fn avoid_selection(rect: Rect, selection: Rect, screen: Rect) -> Rect {
    let keep_out = selection.expand(GAP);
    let overlaps = |r: Rect| {
        r.min.x < keep_out.max.x
            && r.max.x > keep_out.min.x
            && r.min.y < keep_out.max.y
            && r.max.y > keep_out.min.y
    };
    if !overlaps(rect) {
        return rect;
    }
    let size = rect.size();
    let candidates = [
        pos2(keep_out.max.x, rect.min.y),          // right of it
        pos2(keep_out.min.x - size.x, rect.min.y), // left of it
        pos2(rect.min.x, keep_out.max.y),          // below it
        pos2(rect.min.x, keep_out.min.y - size.y), // above it
    ];
    let mut best: Option<(f32, Rect)> = None;
    for p in candidates {
        let r = Rect::from_min_size(p, size);
        if screen.contains_rect(r) && !overlaps(r) {
            let d = (p - rect.min).length();
            if best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, r));
            }
        }
    }
    best.map_or(rect, |(_, r)| r)
}

/// One docked panel's request for room.
#[allow(dead_code)] // wired by the dock and dialog migrations
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) struct DockRequest {
    pub side: DockSide,
    /// The width (left, right) or height (bottom) it wants when open.
    pub open: f32,
    /// Lower value folds earlier. Docks fold to an icon strip before the canvas
    /// drops below its minimum.
    pub fold_order: u8,
}

/// What each dock gets: its extent, and whether it was folded to a strip.
#[allow(dead_code)] // wired by the dock and dialog migrations
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) struct DockGrant {
    pub side: DockSide,
    pub extent: f32,
    pub folded: bool,
}

/// How big the canvas is after docking, and which docks have to fold so it never
/// drops below [`CANVAS_MIN`]. Grants come back in the order of the requests.
/// A dock that is already a strip gives back nothing more.
#[allow(dead_code)] // wired by the dock and dialog migrations
pub(in crate::app) fn plan_docks(screen: Vec2, requests: &[DockRequest]) -> (Vec2, Vec<DockGrant>) {
    let mut grants: Vec<DockGrant> = requests
        .iter()
        .map(|r| DockGrant {
            side: r.side,
            extent: r.open,
            folded: false,
        })
        .collect();
    let canvas = |g: &[DockGrant]| {
        let mut c = screen;
        for d in g {
            match d.side {
                DockSide::Left | DockSide::Right => c.x -= d.extent,
                DockSide::Bottom => c.y -= d.extent,
            }
        }
        c
    };
    // Fold in the requested order until the canvas fits (or nothing is left to fold).
    let mut order: Vec<usize> = (0..requests.len()).collect();
    order.sort_by_key(|&i| (requests[i].fold_order, i));
    for i in order {
        let c = canvas(&grants);
        if c.x >= CANVAS_MIN.x && c.y >= CANVAS_MIN.y {
            break;
        }
        grants[i].extent = STRIP.min(grants[i].extent);
        grants[i].folded = true;
    }
    (canvas(&grants), grants)
}

/// The smallest size a window may be resized to: its declared minimum, but never
/// more than the screen leaves room for.
#[allow(dead_code)] // wired by the dock and dialog migrations
pub(in crate::app) fn clamp_min(min: [f32; 2], screen: Rect) -> Vec2 {
    vec2(
        min[0].min(screen.width() - 2.0 * GAP).max(1.0),
        min[1].min(screen.height() - 2.0 * GAP).max(1.0),
    )
}

/// The position a dialog opens at: centred on the screen.
#[allow(dead_code)] // wired by the dock and dialog migrations
pub(in crate::app) fn centred(size: Vec2, screen: Rect) -> Pos2 {
    screen.center() - size / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen() -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(1366.0, 768.0))
    }

    #[test]
    fn off_screen_comes_back() {
        let r = Rect::from_min_size(pos2(1300.0, -50.0), vec2(300.0, 200.0));
        let k = keep_on_screen(r, screen());
        assert!(screen().contains_rect(k));
        assert_eq!(k.size(), r.size());
    }

    #[test]
    fn too_big_shrinks_to_the_screen() {
        let r = Rect::from_min_size(pos2(0.0, 0.0), vec2(5000.0, 5000.0));
        assert_eq!(keep_on_screen(r, screen()), screen());
    }

    #[test]
    fn snaps_to_the_right_edge() {
        let r = Rect::from_min_size(pos2(1366.0 - 300.0 - 20.0, 100.0), vec2(300.0, 200.0));
        let s = snap_to_edges(r, screen());
        assert_eq!(s.max.x, 1366.0 - GAP);
        assert_eq!(s.min.y, 100.0);
    }

    #[test]
    fn far_from_edges_does_not_snap() {
        let r = Rect::from_min_size(pos2(400.0, 300.0), vec2(300.0, 200.0));
        assert_eq!(snap_to_edges(r, screen()), r);
    }

    #[test]
    fn moves_aside_from_the_selection() {
        let sel = Rect::from_min_size(pos2(500.0, 300.0), vec2(100.0, 80.0));
        let panel = Rect::from_min_size(pos2(450.0, 250.0), vec2(300.0, 200.0));
        let moved = avoid_selection(panel, sel, screen());
        assert!(!moved.intersects(sel));
        assert!(screen().contains_rect(moved));
    }

    #[test]
    fn clear_panel_stays_put() {
        let sel = Rect::from_min_size(pos2(500.0, 300.0), vec2(100.0, 80.0));
        let panel = Rect::from_min_size(pos2(900.0, 50.0), vec2(300.0, 200.0));
        assert_eq!(avoid_selection(panel, sel, screen()), panel);
    }

    #[test]
    fn hopeless_case_keeps_the_placement() {
        let sel = screen().shrink(2.0);
        let panel = Rect::from_min_size(pos2(100.0, 100.0), vec2(300.0, 200.0));
        assert_eq!(avoid_selection(panel, sel, screen()), panel);
    }

    #[test]
    fn docks_fit_at_1920() {
        let req = [
            DockRequest {
                side: DockSide::Left,
                open: 320.0,
                fold_order: 1,
            },
            DockRequest {
                side: DockSide::Right,
                open: 360.0,
                fold_order: 0,
            },
        ];
        let (canvas, g) = plan_docks(vec2(1920.0, 1080.0), &req);
        assert!(g.iter().all(|d| !d.folded));
        assert_eq!(canvas.x, 1920.0 - 680.0);
    }

    #[test]
    fn docks_fold_to_strips_at_1366_in_order() {
        let req = [
            DockRequest {
                side: DockSide::Left,
                open: 320.0,
                fold_order: 1,
            },
            DockRequest {
                side: DockSide::Right,
                open: 360.0,
                fold_order: 0,
            },
        ];
        let (canvas, g) = plan_docks(vec2(1366.0, 768.0), &req);
        // 1366 - 680 = 686 >= 480: nothing folds yet.
        assert!(g.iter().all(|d| !d.folded));
        assert!(canvas.x >= CANVAS_MIN.x);
        let req = [
            DockRequest {
                side: DockSide::Left,
                open: 400.0,
                fold_order: 1,
            },
            DockRequest {
                side: DockSide::Right,
                open: 520.0,
                fold_order: 0,
            },
        ];
        let (canvas, g) = plan_docks(vec2(1366.0, 768.0), &req);
        // 1366 - 920 = 446 < 480: the lower fold_order (right) folds first.
        assert!(g[1].folded && !g[0].folded);
        assert_eq!(g[1].extent, STRIP);
        assert!(canvas.x >= CANVAS_MIN.x);
    }

    #[test]
    fn minimum_never_exceeds_the_screen() {
        let small = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 300.0));
        let m = clamp_min([900.0, 900.0], small);
        assert!(m.x <= 300.0 && m.y <= 300.0);
    }

    #[test]
    fn dialogs_centre() {
        let p = centred(vec2(400.0, 200.0), screen());
        assert_eq!(p, pos2(483.0, 284.0));
    }
}
