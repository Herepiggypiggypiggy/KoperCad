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
    for planned in order {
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
        shifted.push(Rect {
            x: lo,
            y: target.y - RAIL_BAND_MM / 2.0,
            w: hi - lo,
            h: RAIL_BAND_MM,
        });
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
        let clear = shifted.iter().all(|r| {
            fixed.iter().all(|f| f.gap(r) >= DUCT_CLEAR_MM)
                && others.iter().all(|o| o.gap(r) >= DUCT_CLEAR_MM)
                && duct_rects.iter().all(|d| d.gap(r) >= DUCT_CLEAR_MM)
        });
        if !inside || !clear {
            plan.notes.push(format!(
                "The empty rail at y {:.0} mm was left as it is: the row planned for it would not keep its clearances there.",
                target.y
            ));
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
        plan.reused.push(target.clone());
        fixed.extend(shifted.iter().copied());
        let id = target.id;
        free.retain(|r| r.id != id);
    }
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
}
