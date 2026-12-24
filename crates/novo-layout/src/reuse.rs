//! Place all reusing the rails the person added by hand and left empty.
//!
//! The planner lays out its own rows. A hand-added empty rail used to stay
//! empty beside them (CAB-210). [`reuse_empty_rails`] runs on the finished
//! plan: each planned row is moved onto the nearest empty horizontal rail
//! when the row still fits there with its clearances, and the planned rail
//! is dropped. A row that cannot move keeps its own rail and the empty one
//! stays, with a note saying why.

use crate::plan::Plan;
use crate::rules::{DUCT_CLEAR_MM, Explanation, Spec};
use crate::{Placement, RAIL_BAND_MM, Rail, Rect};

/// Moves planned rows onto empty hand-added rails. `rails` and `placements`
/// are what is stored on the plate, `usable` the plate's usable area and
/// `specs` the sizes of the devices in `plan`.
pub fn reuse_empty_rails(
    plan: &mut Plan,
    why: &mut Explanation,
    rails: &[Rail],
    placements: &[Placement],
    ducts: &[Rect],
    usable: Rect,
    specs: &[Spec],
) {
    let mut free: Vec<&Rail> = rails
        .iter()
        .filter(|r| !r.vertical && !placements.iter().any(|p| p.rail == Some(r.id)))
        .collect();
    if free.is_empty() {
        return;
    }
    let mut fixed: Vec<Rect> = placements.iter().map(Placement::footprint).collect();
    fixed.extend_from_slice(ducts);
    let size_of = |id: u64| specs.iter().find(|s| s.id == id).map(|s| s.size);
    let mut order: Vec<Rail> = plan.rails.clone();
    order.sort_by(|a, b| a.y.total_cmp(&b.y));
    // A hand-added rail is offered to the planned row nearest to it only: a
    // row far away would have to jump over the others.
    let nearest = |r: &Rail| -> Option<u64> {
        order
            .iter()
            .filter(|p| plan.placements.iter().any(|q| q.rail == p.id))
            .min_by(|a, b| (a.y - r.y).abs().total_cmp(&(b.y - r.y).abs()))
            .map(|p| p.id)
    };
    let owner: Vec<(u64, Option<u64>)> = free.iter().map(|r| (r.id, nearest(r))).collect();
    for planned in order.clone() {
        let row: Vec<usize> = plan
            .placements
            .iter()
            .enumerate()
            .filter(|(_, p)| p.rail == planned.id)
            .map(|(i, _)| i)
            .collect();
        if row.is_empty() || free.is_empty() {
            continue;
        }
        let rect_at = |i: usize, dy: f64, plan: &Plan| -> Option<Rect> {
            let p = &plan.placements[i];
            let s = size_of(p.id)?;
            Some(Rect {
                x: p.x,
                y: p.y + dy,
                w: s.width,
                h: s.height,
            })
        };
        let (mut lo, mut hi) = (f64::MAX, f64::MIN);
        for &i in &row {
            if let Some(r) = rect_at(i, 0.0, plan) {
                lo = lo.min(r.x);
                hi = hi.max(r.right());
            }
        }
        // The nearest empty rail that spans the whole row.
        let mut best: Option<(usize, f64)> = None;
        for (n, r) in free.iter().enumerate() {
            if r.x > lo + 0.5 || r.x + r.length < hi - 0.5 {
                continue;
            }
            if !owner
                .iter()
                .any(|(id, o)| *id == r.id && *o == Some(planned.id))
            {
                continue;
            }
            let d = (r.y - planned.y).abs();
            if best.is_none_or(|(_, b)| d < b) {
                best = Some((n, d));
            }
        }
        let Some((n, _)) = best else { continue };
        let target = free[n];
        let dy = target.y - planned.y;
        // Where the row would stand: devices, and the rail's band.
        let mut shifted: Vec<Rect> = row.iter().filter_map(|&i| rect_at(i, dy, plan)).collect();
        // The rail keeps to the planned row's extent: a hand-added rail that
        // runs under the trunk duct is cut back to where the row starts.
        let start = target.x.max(planned.x);
        let end = (target.x + target.length).min(planned.x + planned.length);
        let band = Rect {
            x: start,
            y: target.y - RAIL_BAND_MM / 2.0,
            w: end - start,
            h: RAIL_BAND_MM,
        };
        let device_count = shifted.len();
        shifted.push(band);
        let inside = shifted.iter().all(|r| usable.contains(r));
        let others: Vec<Rect> = plan
            .placements
            .iter()
            .enumerate()
            .filter(|(i, _)| !row.contains(i))
            .filter_map(|(i, _)| rect_at(i, 0.0, plan))
            .collect();
        let duct_rects: Vec<Rect> = plan
            .ducts
            .iter()
            .map(|d| {
                if d.vertical {
                    Rect {
                        x: d.x - d.width / 2.0,
                        y: d.y,
                        w: d.width,
                        h: d.length,
                    }
                } else {
                    Rect {
                        x: d.x,
                        y: d.y - d.width / 2.0,
                        w: d.length,
                        h: d.width,
                    }
                }
            })
            .collect();
        // A rail may run up to RAIL_DUCT_CLEAR_MM from a duct (the planner's own rails do), a
        // device keeps DUCT_CLEAR_MM.
        let clear = shifted.iter().enumerate().all(|(n, r)| {
            let to_duct = if n < device_count {
                DUCT_CLEAR_MM
            } else {
                crate::rules::RAIL_DUCT_CLEAR_MM
            };
            fixed.iter().all(|f| f.gap(r) >= to_duct)
                && others.iter().all(|o| o.gap(r) >= DUCT_CLEAR_MM)
                && duct_rects.iter().all(|d| d.gap(r) >= to_duct)
        });
        if !inside || !clear {
            let note = format!(
                "Empty rail at {:.0} mm not used: a row there would break clearance",
                target.y
            );
            if !plan.notes.contains(&note) {
                plan.notes.push(note);
            }
            continue;
        }
        for &i in &row {
            let p = &mut plan.placements[i];
            p.y += dy;
            p.rail = target.id;
        }
        for d in &mut why.decisions {
            if d.rail == Some(planned.id) {
                d.rail = Some(target.id);
            }
        }
        for r in &mut why.rows {
            if r.rail == planned.id {
                r.rail = target.id;
            }
        }
        plan.rails.retain(|r| r.id != planned.id);
        plan.reused.push(Rail {
            x: start,
            length: end - start,
            ..target.clone()
        });
        fixed.extend(shifted.iter().copied());
        let id = target.id;
        free.retain(|r| r.id != id);
    }
}

/// Puts devices the plan left unplaced back into free stretches of the plate's rails, one that
/// lost its only device included: a device taken off a rail leaves its slot, and Place all returns it there instead of
/// needing a new row on a plate with no room for one. A slot must keep the default gap to its
/// neighbours and the rail's end allowance, stay clear of ducts and of everything else on the plate,
/// and the device sits centred on the rail as the planner puts it.
pub fn fill_rail_gaps(
    plan: &mut Plan,
    rails: &[Rail],
    placements: &[Placement],
    ducts: &[Rect],
    usable: Rect,
    specs: &[Spec],
    gap: f64,
) {
    if plan.unplaced.is_empty() {
        return;
    }
    let size_of = |id: u64| specs.iter().find(|s| s.id == id).map(|s| s.size);
    let mut left: Vec<u64> = Vec::new();
    for id in std::mem::take(&mut plan.unplaced) {
        let Some(size) = size_of(id) else {
            left.push(id);
            continue;
        };
        let mut chosen: Option<(u64, f64, f64)> = None;
        'rails: for rail in rails.iter().filter(|r| !r.vertical) {
            let mut row: Vec<Rect> = placements
                .iter()
                .filter(|p| p.rail == Some(rail.id))
                .map(Placement::footprint)
                .collect();
            row.extend(
                plan.placements
                    .iter()
                    .filter(|p| p.rail == rail.id)
                    .filter_map(|p| {
                        let s = size_of(p.id)?;
                        Some(Rect {
                            x: p.x,
                            y: p.y,
                            w: s.width,
                            h: s.height,
                        })
                    }),
            );
            row.sort_by(|a, b| a.x.total_cmp(&b.x));
            let y = rail.y - size.height / 2.0;
            let lo = rail.x + crate::stock::RAIL_END_MM;
            let hi = rail.x + rail.length - crate::stock::RAIL_END_MM;
            let mut starts = vec![lo];
            starts.extend(row.iter().map(|r| r.right() + gap));
            for x in starts {
                let rect = Rect {
                    x,
                    y,
                    w: size.width,
                    h: size.height,
                };
                if rect.right() > hi + 1e-6 || !usable.contains(&rect) {
                    continue;
                }
                let others: Vec<Rect> = placements
                    .iter()
                    .map(Placement::footprint)
                    .chain(plan.placements.iter().filter_map(|p| {
                        let s = size_of(p.id)?;
                        Some(Rect {
                            x: p.x,
                            y: p.y,
                            w: s.width,
                            h: s.height,
                        })
                    }))
                    .collect();
                let clear = others.iter().all(|o| o.gap(&rect) >= gap - 1e-6)
                    && ducts
                        .iter()
                        .all(|d| d.gap(&rect) >= crate::rules::RAIL_DUCT_CLEAR_MM - 1e-6)
                    && plan.ducts.iter().all(|d| {
                        let r = if d.vertical {
                            Rect {
                                x: d.x - d.width / 2.0,
                                y: d.y,
                                w: d.width,
                                h: d.length,
                            }
                        } else {
                            Rect {
                                x: d.x,
                                y: d.y - d.width / 2.0,
                                w: d.length,
                                h: d.width,
                            }
                        };
                        r.gap(&rect) >= crate::rules::RAIL_DUCT_CLEAR_MM - 1e-6
                    });
                if clear {
                    chosen = Some((rail.id, x, y));
                    break 'rails;
                }
            }
        }
        match chosen {
            Some((rail, x, y)) => {
                plan.placements
                    .push(crate::plan::Proposed { id, x, y, rail });
            }
            None => left.push(id),
        }
    }
    plan.unplaced = left;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::Proposed;

    fn spec(id: u64) -> Spec {
        Spec::from_candidate(&crate::plan::Candidate {
            id,
            size: crate::Size {
                width: 18.0,
                height: 90.0,
                guessed: false,
            },
            sort_key: "K1".into(),
        })
    }

    fn plan_one(y_rail: f64) -> (Plan, Explanation) {
        let plan = Plan {
            rails: vec![Rail {
                id: 5,
                x: 20.0,
                y: y_rail,
                length: 300.0,
                vertical: false,
            }],
            placements: vec![Proposed {
                id: 1,
                x: 30.0,
                y: y_rail - 45.0,
                rail: 5,
            }],
            ..Plan::default()
        };
        (plan, Explanation::default())
    }

    const USABLE: Rect = Rect {
        x: 20.0,
        y: 20.0,
        w: 400.0,
        h: 400.0,
    };

    #[test]
    fn a_device_that_was_alone_on_its_rail_goes_back_onto_it() {
        let rail = Rail {
            id: 2,
            x: 20.0,
            y: 160.0,
            length: 38.0,
            vertical: false,
        };
        let mut plan = Plan {
            unplaced: vec![1],
            ..Plan::default()
        };
        fill_rail_gaps(&mut plan, &[rail], &[], &[], USABLE, &[spec(1)], 10.0);
        assert!(plan.unplaced.is_empty(), "{:?}", plan.unplaced);
        assert_eq!(plan.placements[0].rail, 2);
        assert_eq!((plan.placements[0].x, plan.placements[0].y), (30.0, 115.0));
    }

    #[test]
    fn row_moves_onto_the_empty_rail() {
        let (mut plan, mut why) = plan_one(100.0);
        let hand = Rail {
            id: 2,
            x: 20.0,
            y: 160.0,
            length: 350.0,
            vertical: false,
        };
        reuse_empty_rails(&mut plan, &mut why, &[hand], &[], &[], USABLE, &[spec(1)]);
        assert!(plan.rails.is_empty());
        assert_eq!(plan.reused.len(), 1);
        assert_eq!(plan.placements[0].rail, 2);
        assert_eq!(plan.placements[0].y, 115.0);
    }

    #[test]
    fn rail_too_short_is_left_alone() {
        let (mut plan, mut why) = plan_one(100.0);
        let hand = Rail {
            id: 2,
            x: 20.0,
            y: 160.0,
            length: 20.0,
            vertical: false,
        };
        reuse_empty_rails(&mut plan, &mut why, &[hand], &[], &[], USABLE, &[spec(1)]);
        assert_eq!(plan.rails.len(), 1);
        assert!(plan.reused.is_empty());
    }

    #[test]
    fn row_that_would_leave_the_plate_is_refused_with_a_note() {
        let (mut plan, mut why) = plan_one(100.0);
        let hand = Rail {
            id: 2,
            x: 20.0,
            y: 410.0,
            length: 350.0,
            vertical: false,
        };
        reuse_empty_rails(&mut plan, &mut why, &[hand], &[], &[], USABLE, &[spec(1)]);
        assert_eq!(plan.rails.len(), 1);
        assert_eq!(plan.notes.len(), 1);
    }

    #[test]
    fn a_rail_under_the_trunk_duct_is_cut_back_to_the_row() {
        let (mut plan, mut why) = plan_one(100.0);
        plan.rails[0].x = 60.0;
        plan.rails[0].length = 300.0;
        plan.placements[0].x = 70.0;
        plan.ducts.push(crate::plan::PlannedDuct {
            x: 35.0,
            y: 20.0,
            length: 380.0,
            vertical: true,
            width: 30.0,
            height: 40.0,
            class: crate::rules::Class::Mixed,
        });
        let hand = Rail {
            id: 2,
            x: 10.0,
            y: 160.0,
            length: 400.0,
            vertical: false,
        };
        let usable = Rect {
            x: 0.0,
            y: 0.0,
            w: 500.0,
            h: 500.0,
        };
        reuse_empty_rails(&mut plan, &mut why, &[hand], &[], &[], usable, &[spec(1)]);
        assert_eq!(plan.reused.len(), 1);
        assert_eq!(plan.reused[0].x, 60.0);
        assert_eq!(plan.reused[0].length, 300.0);
    }
}
