//! Align and spread a multi-selection in the 3D view: line devices up on
//! their left, right, top or bottom edge or on a shared centre line, or
//! spread them so the free space between neighbours is equal. The moves are
//! one group edit (one undo step) and the Cabinet checks flag what the new
//! positions break, like any other move.
//!
//! Where the user finds it: select two or more devices in the 3D view; the
//! Align strip appears at the bottom of the view. Also View > 3D > Align and
//! spread, and Ctrl+K "align".

use std::collections::BTreeSet;

use eframe::egui;
use novo_layout::Rect;
use novo_layout::state::CabinetLayout;
use novo_view3d::scene::{ItemId, ItemKind};

use crate::app::NovoApp;
use crate::app::view3d::moves::Edit;

/// What to do with the selected devices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum Op {
    Left,
    CentreX,
    Right,
    Top,
    CentreY,
    Bottom,
    SpreadAcross,
    SpreadDown,
}

/// `(command id, button label, hint)` for every operation.
pub(in crate::app) const OPS: [(&str, &str, &str, Op); 8] = [
    (
        "view.3d_align_left",
        "Left",
        "Line the left edges up",
        Op::Left,
    ),
    (
        "view.3d_align_hcentre",
        "Centre",
        "Line the centres up on one vertical line",
        Op::CentreX,
    ),
    (
        "view.3d_align_right",
        "Right",
        "Line the right edges up",
        Op::Right,
    ),
    ("view.3d_align_top", "Top", "Line the top edges up", Op::Top),
    (
        "view.3d_align_vcentre",
        "Middle",
        "Line the centres up on one horizontal line",
        Op::CentreY,
    ),
    (
        "view.3d_align_bottom",
        "Bottom",
        "Line the bottom edges up",
        Op::Bottom,
    ),
    (
        "view.3d_spread_h",
        "Spread across",
        "Equal space between the devices from left to right (needs three)",
        Op::SpreadAcross,
    ),
    (
        "view.3d_spread_v",
        "Spread down",
        "Equal space between the devices from top to bottom (needs three)",
        Op::SpreadDown,
    ),
];

impl Op {
    pub(in crate::app) fn from_command(id: &str) -> Option<Op> {
        OPS.iter().find(|o| o.0 == id).map(|o| o.3)
    }

    pub(in crate::app) fn needs(self) -> usize {
        match self {
            Op::SpreadAcross | Op::SpreadDown => 3,
            _ => 2,
        }
    }
}

/// The new top left of every selected device that has to move.
pub(in crate::app) fn arrange(
    layout: &CabinetLayout,
    selection: &BTreeSet<ItemId>,
    op: Op,
) -> Option<Edit> {
    let ids: Vec<u64> = selection
        .iter()
        .filter(|i| i.kind == ItemKind::Device)
        .map(|i| i.raw)
        .collect();
    arrange_devices(layout, &ids, op)
}

/// Why `op` is refused for `ids` beyond there being nothing to move: a spread
/// that would run the devices into each other, or down would take a device
/// off its rail. `None` when it can go ahead.
pub(in crate::app) fn refusal(
    layout: &CabinetLayout,
    ids: &[u64],
    op: Op,
) -> Option<(&'static str, &'static str)> {
    if !matches!(op, Op::SpreadAcross | Op::SpreadDown) {
        return None;
    }
    let mut boxes: Vec<Rect> = Vec::new();
    for id in ids.iter().filter(|id| !layout.off_plate.contains_key(id)) {
        if let Some(p) = layout.placements.iter().find(|p| p.id == *id) {
            boxes.push(p.footprint());
            if op == Op::SpreadDown && p.rail.is_some() {
                return Some((
                    "Spread: stays on its rail",
                    "A device on a rail stays on it: spread down only moves devices that are not on a rail.",
                ));
            }
        }
    }
    if boxes.len() < op.needs() {
        return None;
    }
    let (lo, hi, used) = if op == Op::SpreadAcross {
        (
            boxes.iter().map(|b| b.x).fold(f64::MAX, f64::min),
            boxes.iter().map(|b| b.right()).fold(f64::MIN, f64::max),
            boxes.iter().map(|b| b.w).sum::<f64>(),
        )
    } else {
        (
            boxes.iter().map(|b| b.y).fold(f64::MAX, f64::min),
            boxes.iter().map(|b| b.bottom()).fold(f64::MIN, f64::max),
            boxes.iter().map(|b| b.h).sum::<f64>(),
        )
    };
    (hi - lo - used < -1e-9).then_some((
        "Spread: no room",
        "These devices need more room than they have: not spread.",
    ))
}

/// [`arrange`] for a list of device ids (the Cabinet's selection).
pub(in crate::app) fn arrange_devices(layout: &CabinetLayout, ids: &[u64], op: Op) -> Option<Edit> {
    if refusal(layout, ids, op).is_some() {
        return None;
    }
    // Devices on the door or another surface have their own coordinates:
    // they are not lined up with the plate's.
    let mut boxes: Vec<(u64, Rect)> = ids
        .iter()
        .filter(|id| !layout.off_plate.contains_key(id))
        .filter_map(|id| {
            layout
                .placements
                .iter()
                .find(|p| p.id == *id)
                .map(|p| (p.id, p.footprint()))
        })
        .collect();
    if boxes.len() < op.needs() {
        return None;
    }
    let min = |f: &dyn Fn(&Rect) -> f64| boxes.iter().map(|b| f(&b.1)).fold(f64::MAX, f64::min);
    let max = |f: &dyn Fn(&Rect) -> f64| boxes.iter().map(|b| f(&b.1)).fold(f64::MIN, f64::max);
    let mut to: Vec<(u64, f64, f64)> = Vec::new();
    match op {
        Op::Left => {
            let x = min(&|r| r.x);
            to.extend(boxes.iter().map(|(id, r)| (*id, x, r.y)));
        }
        Op::Right => {
            let right = max(&|r| r.right());
            to.extend(boxes.iter().map(|(id, r)| (*id, right - r.w, r.y)));
        }
        Op::CentreX => {
            let c = (min(&|r| r.x) + max(&|r| r.right())) / 2.0;
            to.extend(boxes.iter().map(|(id, r)| (*id, c - r.w / 2.0, r.y)));
        }
        Op::Top => {
            let y = min(&|r| r.y);
            to.extend(boxes.iter().map(|(id, r)| (*id, r.x, y)));
        }
        Op::Bottom => {
            let bottom = max(&|r| r.bottom());
            to.extend(boxes.iter().map(|(id, r)| (*id, r.x, bottom - r.h)));
        }
        Op::CentreY => {
            let c = (min(&|r| r.y) + max(&|r| r.bottom())) / 2.0;
            to.extend(boxes.iter().map(|(id, r)| (*id, r.x, c - r.h / 2.0)));
        }
        Op::SpreadAcross => {
            boxes.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
            let span = boxes.last()?.1.right() - boxes[0].1.x;
            let used: f64 = boxes.iter().map(|b| b.1.w).sum();
            let gap = (span - used) / (boxes.len() - 1) as f64;
            let sizes: Vec<f64> = boxes.iter().map(|b| b.1.w).collect();
            let at = spread_places(boxes[0].1.x, gap, &sizes);
            to.extend(boxes.iter().zip(at).map(|((id, r), x)| (*id, x, r.y)));
        }
        Op::SpreadDown => {
            boxes.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
            let span = boxes.last()?.1.bottom() - boxes[0].1.y;
            let used: f64 = boxes.iter().map(|b| b.1.h).sum();
            let gap = (span - used) / (boxes.len() - 1) as f64;
            let sizes: Vec<f64> = boxes.iter().map(|b| b.1.h).collect();
            let at = spread_places(boxes[0].1.y, gap, &sizes);
            to.extend(boxes.iter().zip(at).map(|((id, r), y)| (*id, r.x, y)));
        }
    }
    // Only what actually moves, so an already aligned selection is no edit.
    let devices: Vec<(u64, f64, f64)> = to
        .into_iter()
        .filter(|(id, x, y)| {
            boxes
                .iter()
                .find(|b| b.0 == *id)
                .is_some_and(|b| (b.1.x - x).abs() > 1e-9 || (b.1.y - y).abs() > 1e-9)
        })
        .collect();
    (!devices.is_empty()).then_some(Edit::Group {
        devices,
        rails: Vec::new(),
    })
}

/// The places of devices `sizes` long spread from `first` with `gap` between
/// them: the ends exact, the ones between in whole millimetres. When rounding
/// would run two of them into each other (a gap under a millimetre) the exact
/// places are kept.
fn spread_places(first: f64, gap: f64, sizes: &[f64]) -> Vec<f64> {
    let mut exact = Vec::with_capacity(sizes.len());
    let mut at = first;
    for size in sizes {
        exact.push(at);
        at += size + gap;
    }
    let last = sizes.len() - 1;
    let rounded: Vec<f64> = exact
        .iter()
        .enumerate()
        .map(|(i, x)| if i == 0 || i == last { *x } else { x.round() })
        .collect();
    let clear = rounded
        .windows(2)
        .zip(sizes)
        .all(|(w, size)| w[0] + size <= w[1] + 1e-9);
    if clear { rounded } else { exact }
}

/// The Align strip, bottom centre of the view; the operation clicked.
pub(in crate::app) fn strip(ctx: &egui::Context, view: egui::Rect, devices: usize) -> Option<Op> {
    let mut picked = None;
    crate::app::panel::Float::new(
        "view3d_align",
        view,
        egui::Align2::CENTER_BOTTOM,
        egui::pos2(view.center().x, view.bottom() - 12.0),
    )
    .dock("Align and spread")
    .show(ctx, |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Align");
                for (_, label, hint, op) in OPS {
                    let enough = devices >= op.needs();
                    if ui
                        .add_enabled(enough, egui::Button::new(label))
                        .on_hover_text(hint)
                        .clicked()
                    {
                        picked = Some(op);
                    }
                }
            });
        });
    });
    picked
}

impl NovoApp {
    /// Runs `op` on the devices selected in the 3D view.
    pub(in crate::app) fn view3d_arrange(&mut self, op: Op) {
        let Some(document) = self.backend.document() else {
            return;
        };
        let project = document.project();
        let Some(id) = crate::app::view3d::enclosure(project, self.cabinet.location.as_ref())
        else {
            return;
        };
        let Some(layout) = novo_layout::model::load(project, id) else {
            return;
        };
        let selection = self.view3d.view.state.selection.clone();
        match arrange(&layout, &selection, op) {
            Some(Edit::Group { devices, rails }) => self.view3d_move_group(id, devices, rails),
            _ => {
                let ids: Vec<u64> = selection
                    .iter()
                    .filter(|i| i.kind == ItemKind::Device)
                    .map(|i| i.raw)
                    .collect();
                self.arrange_failed(Some(&layout), &ids, op, true);
            }
        }
    }

    /// Nothing moved. In the 3D view a refusal is a transient triangle on the
    /// devices, like the other refused edits; the Cabinet view has no such
    /// triangles, so it says the reason in its status line. Otherwise there
    /// was nothing to do.
    pub(in crate::app) fn arrange_failed(
        &mut self,
        layout: Option<&CabinetLayout>,
        ids: &[u64],
        op: Op,
        in_3d: bool,
    ) {
        match layout.and_then(|l| refusal(l, ids, op)) {
            Some((_, line)) if !in_3d => self.message(crate::app::Level::Info, line),
            Some((title, line)) => self.view3d.flags.refuse(
                title,
                &[line],
                ids.iter()
                    .map(|d| novo_flags::Anchor::Device(d.to_string()))
                    .collect(),
            ),
            None => self.message(
                crate::app::Level::Info,
                "Select two or more devices that are not lined up yet (three to spread).",
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_layout::{Margins, Placement, Plate, Size};

    fn placement(id: u64, x: f64, y: f64, w: f64, h: f64) -> Placement {
        Placement {
            id,
            x,
            y,
            rotated: false,
            size: Size {
                width: w,
                height: h,
                guessed: false,
            },
            clearance: None,
            margins: Margins::default(),
            rail: None,
        }
    }

    fn layout() -> CabinetLayout {
        let mut l = CabinetLayout::new(Plate {
            width: 600.0,
            height: 800.0,
            margin: 10.0,
        });
        l.placements = vec![
            placement(1, 100.0, 100.0, 40.0, 80.0),
            placement(2, 150.0, 130.0, 60.0, 60.0),
            placement(3, 400.0, 110.0, 20.0, 100.0),
        ];
        l
    }

    fn all() -> BTreeSet<ItemId> {
        (1..=3).map(|i| ItemId::new(ItemKind::Device, i)).collect()
    }

    fn moves(e: Option<Edit>) -> Vec<(u64, f64, f64)> {
        match e {
            Some(Edit::Group { mut devices, .. }) => {
                devices.sort_by_key(|d| d.0);
                devices
            }
            other => panic!("not a group edit: {other:?}"),
        }
    }

    #[test]
    fn left_and_right_use_the_outermost_edges() {
        let l = layout();
        // Device 1 already starts at the left-most x, so only 2 and 3 move.
        assert_eq!(
            moves(arrange(&l, &all(), Op::Left)),
            vec![(2, 100.0, 130.0), (3, 100.0, 110.0)]
        );
        // Right-most edge is 420.
        assert_eq!(
            moves(arrange(&l, &all(), Op::Right)),
            vec![(1, 380.0, 100.0), (2, 360.0, 130.0)]
        );
    }

    #[test]
    fn centres_share_the_middle_of_the_whole_selection() {
        let l = layout();
        // x from 100 to 420: centre 260.
        let m = moves(arrange(&l, &all(), Op::CentreX));
        assert_eq!(m[0], (1, 240.0, 100.0));
        assert_eq!(m[2], (3, 250.0, 110.0));
        // y from 100 to 210: centre 155.
        let m = moves(arrange(&l, &all(), Op::CentreY));
        assert_eq!(m[0], (1, 100.0, 115.0));
    }

    #[test]
    fn top_and_bottom_line_the_edges_up() {
        let l = layout();
        let m = moves(arrange(&l, &all(), Op::Top));
        assert!(m.iter().all(|d| d.2 == 100.0));
        let m = moves(arrange(&l, &all(), Op::Bottom));
        // Lowest bottom is 210; each device ends there.
        assert!(m.iter().all(|(id, _, y)| {
            (y + [80.0, 60.0, 100.0][*id as usize - 1] - 210.0).abs() < 1e-9
        }));
    }

    #[test]
    fn spreading_leaves_equal_gaps_and_keeps_the_ends() {
        let l = layout();
        let m = moves(arrange(&l, &all(), Op::SpreadAcross));
        // Span 100..420 = 320, widths 120, free 200, two gaps of 100.
        // Device 1 keeps x 100 and device 3 ends at 420: only 2 moves.
        assert_eq!(m, vec![(2, 240.0, 130.0)]);
    }

    #[test]
    fn too_few_devices_or_nothing_to_move_is_no_edit() {
        let l = layout();
        let one = BTreeSet::from([ItemId::new(ItemKind::Device, 1)]);
        assert!(arrange(&l, &one, Op::Left).is_none());
        let two = BTreeSet::from([
            ItemId::new(ItemKind::Device, 1),
            ItemId::new(ItemKind::Device, 2),
        ]);
        assert!(arrange(&l, &two, Op::SpreadAcross).is_none(), "needs three");
        let mut aligned = layout();
        aligned.placements[1].x = 100.0;
        assert!(arrange(&aligned, &two, Op::Left).is_none());
    }

    #[test]
    fn spread_down_refuses_a_device_on_a_rail_and_loose_ones_spread() {
        let mut l = layout();
        for (p, y) in l.placements.iter_mut().zip([100.0, 300.0, 600.0]) {
            p.y = y;
        }
        let ids = [1, 2, 3];
        assert!(refusal(&l, &ids, Op::SpreadDown).is_none(), "all loose");
        l.placements[1].rail = Some(9);
        let (title, _) = refusal(&l, &ids, Op::SpreadDown).expect("a rail device");
        assert!(title.len() <= 28);
        assert!(arrange_devices(&l, &ids, Op::SpreadDown).is_none());
        // Across only slides along the rail's run: allowed.
        assert!(refusal(&l, &ids, Op::SpreadAcross).is_none());
    }

    #[test]
    fn rounding_never_runs_devices_into_each_other() {
        // A gap of 0.4 mm: rounded places would overlap, so they stay exact.
        let at = spread_places(0.0, 0.4, &[10.0, 10.0, 10.0, 10.0]);
        assert!(at.windows(2).all(|w| w[0] + 10.0 <= w[1] + 1e-9), "{at:?}");
        // A gap of 3.3: interior places are whole mm, still clear.
        let at = spread_places(0.0, 3.3, &[10.0, 10.0, 10.0, 10.0]);
        assert!(at[1..3].iter().all(|x| (x - x.round()).abs() < 1e-9));
        assert!(at.windows(2).all(|w| w[0] + 10.0 <= w[1] + 1e-9), "{at:?}");
    }

    #[test]
    fn a_spread_that_would_overlap_is_refused_and_interior_places_are_whole_mm() {
        // Three devices 100 wide inside 250 of span: gaps of -25.
        let mut l = layout();
        for (i, p) in l.placements.iter_mut().enumerate() {
            p.size.width = 100.0;
            p.x = 100.0 + i as f64 * 75.0;
        }
        let ids = [1, 2, 3];
        assert!(refusal(&l, &ids, Op::SpreadAcross).is_some());
        assert!(arrange_devices(&l, &ids, Op::SpreadAcross).is_none());
        // Room to spare, an awkward gap: interior places are whole millimetres.
        let mut l = layout();
        for (i, p) in l.placements.iter_mut().enumerate() {
            p.size.width = 50.0;
            p.x = [100.0, 111.0, 333.0][i];
        }
        let Some(Edit::Group { devices, .. }) = arrange_devices(&l, &ids, Op::SpreadAcross) else {
            panic!("spreads");
        };
        assert!(
            devices.iter().all(|d| (d.1 - d.1.round()).abs() < 1e-9),
            "{devices:?}"
        );
    }

    #[test]
    fn devices_on_the_door_are_not_arranged_with_the_plate() {
        let mut l = layout();
        l.off_plate.insert(3, "Door".into());
        let ids = [1, 2, 3];
        // Left only lines up 1 and 2: device 3 stays where it is.
        let m = moves(arrange_devices(&l, &ids, Op::Left));
        assert!(m.iter().all(|d| d.0 != 3), "{m:?}");
        // Two plate devices are too few to spread.
        assert!(arrange_devices(&l, &ids, Op::SpreadAcross).is_none());
    }

    #[test]
    fn every_operation_has_a_unique_command() {
        let ids: BTreeSet<_> = OPS.iter().map(|o| o.0).collect();
        assert_eq!(ids.len(), OPS.len());
        assert_eq!(Op::from_command("view.3d_align_top"), Some(Op::Top));
        assert_eq!(Op::from_command("view.3d_nope"), None);
    }
}
