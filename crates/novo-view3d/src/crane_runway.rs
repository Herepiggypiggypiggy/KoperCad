//! Two or more bridges on one runway, with the anti-collision zones drawn between them.
//!
//! The single-crane scene in [`crate::crane`] is reused as it is: the floor and the runway beams
//! are built once, every bridge adds its own moving parts (end trucks, girder, trolley, hoist, hook
//! and limit flags) and the zones are translucent strips on the floor in front of each bridge, on
//! the side that faces its neighbour. Pure data, no model dependency.
//!
//! What it is: a picture of positions the simulation computed and of the distances a distance unit
//! is set to. What it is not: the distance unit itself (the schematic is), a clearance check
//! against the hooks or loads, or a proof that the zones stop a crane in time.

use crate::crane::{self, CraneLayout, CraneState};
use crate::scene::{Item, ItemId, ItemKind, PlateFrame, Scene};
use glam::Vec3;
use std::sync::Arc;

/// What the runway picture leaves out, shown next to it in the window.
pub const RUNWAY_PICTURE_LEAVES_OUT: &[&str] = &[
    "Every bridge has the generic crane proportions; both share one runway and one span",
    "The zones are the distances you set (estimate): the distance unit in the schematic decides, this picture only shows where they lie",
    "Hooks and loads are not checked against each other",
];

/// Raw ids of crane `c` start at `(c + 1) * CRANE_ID_STRIDE`; the shared parts and zones keep small and
/// separate ranges.
pub const CRANE_ID_STRIDE: u64 = 1_000_000;
const RAW_ZONE: u64 = 900_000;

/// Distances between two neighbouring bridges, measured between the end trucks, m.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoneLayout {
    /// Inside this gap the slow-down output opens.
    pub slow_m: f32,
    /// Inside this gap the stop output opens.
    pub stop_m: f32,
}

impl Default for ZoneLayout {
    fn default() -> Self {
        Self {
            slow_m: 3.0,
            stop_m: 1.0,
        }
    }
}

/// Which zone a gap lies in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Clear,
    Slow,
    Stop,
}

/// Length of an end truck along the runway, m.
pub fn truck_len_m() -> f32 {
    crane::truck_len_mm() / 1000.0
}

/// The gaps between neighbouring bridges, in runway order (nearest end of one truck to the other).
/// Cranes are taken in the order given and sorted by position, so `cranes[0]` need not be first.
pub fn gaps_m(cranes: &[CraneState]) -> Vec<f32> {
    let mut xs: Vec<f32> = cranes.iter().map(|c| c.bridge_m).collect();
    xs.sort_by(|a, b| a.total_cmp(b));
    xs.windows(2).map(|w| w[1] - w[0] - truck_len_m()).collect()
}

/// The zone a gap lies in. A negative gap (bridges overlap) is `Stop`.
pub fn zone_of(gap_m: f32, zones: &ZoneLayout) -> Zone {
    if gap_m <= zones.stop_m {
        Zone::Stop
    } else if gap_m <= zones.slow_m {
        Zone::Slow
    } else {
        Zone::Clear
    }
}

/// Whether the bridges' trucks overlap along the runway: the picture of a collision.
pub fn overlapping(cranes: &[CraneState]) -> bool {
    gaps_m(cranes).iter().any(|g| *g < 0.0)
}

const SLOW_ACTIVE: [u8; 3] = [240, 190, 40];
const SLOW_IDLE: [u8; 3] = [120, 105, 50];
const STOP_ACTIVE: [u8; 3] = [230, 55, 45];
const STOP_IDLE: [u8; 3] = [120, 60, 56];
const ZONE_HEIGHT_MM: f32 = 1500.0;
const ZONE_FLOOR_MM: f32 = 12.0;

/// The scene of every bridge on one runway. Each crane keeps its own state (position, hook, swing,
/// limit flags); the layout and the zone distances are shared. Crane `c` has its item ids moved up
/// by `(c + 1) * CRANE_ID_STRIDE`, so a click on a part tells which crane it belongs to.
pub fn build(layout: &CraneLayout, cranes: &[CraneState], zones: &ZoneLayout) -> Scene {
    build_lit(layout, cranes, zones, None)
}

/// Same, with the lit zone given: `Some(zone)` lights that zone on every pair of neighbours (what
/// the distance units of the schematic say) instead of the one the drawn gap lies in.
pub fn build_lit(
    layout: &CraneLayout,
    cranes: &[CraneState],
    zones: &ZoneLayout,
    lit: Option<Zone>,
) -> Scene {
    let first = cranes.first().cloned().unwrap_or_default();
    let mut scene = Scene::new(PlateFrame {
        width: layout.runway_m * 1000.0,
        height: layout.rail_m * 1000.0,
    });
    scene.items.extend(crane::static_items(layout, &first));
    for (c, state) in cranes.iter().enumerate() {
        for mut item in crane::machine_items(layout, state) {
            item.id = shift(item.id, (c as u64 + 1) * CRANE_ID_STRIDE);
            scene.push(item);
        }
    }
    push_zones(&mut scene, layout, cranes, zones, lit);
    scene.revision = 1;
    scene
}

/// Same, shared for a widget.
pub fn shared(layout: &CraneLayout, cranes: &[CraneState], zones: &ZoneLayout) -> Arc<Scene> {
    Arc::new(build(layout, cranes, zones))
}

/// Which crane (index in the list given to [`build`]) a clicked item belongs to; `None` for the
/// floor, the beams and the zones.
pub fn crane_of(id: ItemId) -> Option<usize> {
    (id.raw >= CRANE_ID_STRIDE).then(|| (id.raw / CRANE_ID_STRIDE - 1) as usize)
}

fn shift(id: ItemId, by: u64) -> ItemId {
    ItemId::new(id.kind, id.raw + by)
}

fn zone_item(raw: u64, x0: f32, x1: f32, z1: f32, h: f32, tint: [u8; 3], label: &str) -> Item {
    let (lo, hi) = (x0.min(x1), x0.max(x1));
    let mut item = crane::boxed(
        raw,
        ItemKind::Other,
        Vec3::new(lo, 0.0, -400.0),
        Vec3::new(hi - lo, h, z1 + 800.0),
        tint,
    );
    item.translucent = true;
    item.label = (!label.is_empty()).then(|| label.into());
    item
}

fn push_zones(
    scene: &mut Scene,
    layout: &CraneLayout,
    cranes: &[CraneState],
    z: &ZoneLayout,
    lit: Option<Zone>,
) {
    if cranes.len() < 2 {
        return;
    }
    let half = crane::truck_len_mm() * 0.5;
    let span = layout.span_m * 1000.0;
    let runway = layout.runway_m * 1000.0;
    let mut order: Vec<usize> = (0..cranes.len()).collect();
    order.sort_by(|a, b| cranes[*a].bridge_m.total_cmp(&cranes[*b].bridge_m));
    for (k, pair) in order.windows(2).enumerate() {
        let (a, b) = (&cranes[pair[0]], &cranes[pair[1]]);
        let xa = a.bridge_m.clamp(0.0, layout.runway_m) * 1000.0 + half;
        let xb = b.bridge_m.clamp(0.0, layout.runway_m) * 1000.0 - half;
        let gap = (xb - xa) / 1000.0;
        let active = lit.unwrap_or_else(|| zone_of(gap, z));
        let (slow, stop) = (z.slow_m * 1000.0, z.stop_m * 1000.0);
        // The zones lie on the free stretch between the trucks, measured from each bridge.
        // Each bridge's own zones reach towards its neighbour: slow first, stop nearest.
        let reach = |from: f32, dir: f32, dist: f32| {
            let end = (from + dir * dist).clamp(0.0, runway);
            (from, end)
        };
        let mid = (xa + xb) * 0.5;
        let bounded = |(s, e): (f32, f32), dir: f32| {
            // Never draw past the middle of the gap when it is wider than the zone.
            if dir > 0.0 {
                (s, e.min(mid.max(s)))
            } else {
                (s, e.max(mid.min(s)))
            }
        };
        // The label follows the lit zone: while one is lit only its strips are named, so the
        // picture never says "slow-down" over a stop that the units report.
        let name = |zone: Zone, text: &'static str| {
            if active == Zone::Clear || active == zone {
                text
            } else {
                ""
            }
        };
        let (slow_name, stop_name) = (
            name(Zone::Slow, "Slow-down zone (estimate)"),
            name(Zone::Stop, "Stop zone (estimate)"),
        );
        let base = RAW_ZONE + k as u64 * 20;
        let (slow_tint, stop_tint) = (
            if active == Zone::Slow {
                SLOW_ACTIVE
            } else {
                SLOW_IDLE
            },
            if active == Zone::Stop {
                STOP_ACTIVE
            } else {
                STOP_IDLE
            },
        );
        for (side, (from, dir)) in [(xa, 1.0f32), (xb, -1.0f32)].into_iter().enumerate() {
            let s = bounded(reach(from, dir, slow), dir);
            let t = bounded(reach(from, dir, stop), dir);
            let off = side as u64 * 4;
            scene.push(zone_item(
                base + off,
                s.0,
                s.1,
                span,
                ZONE_FLOOR_MM,
                slow_tint,
                slow_name,
            ));
            scene.push(zone_item(
                base + off + 1,
                s.0,
                s.1,
                span,
                ZONE_HEIGHT_MM * 0.5,
                slow_tint,
                slow_name,
            ));
            scene.push(zone_item(
                base + off + 2,
                t.0,
                t.1,
                span,
                ZONE_HEIGHT_MM,
                stop_tint,
                stop_name,
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32) -> CraneState {
        CraneState {
            bridge_m: x,
            ..CraneState::default()
        }
    }

    #[test]
    fn zones_follow_the_gap() {
        let z = ZoneLayout::default();
        assert_eq!(zone_of(5.0, &z), Zone::Clear);
        assert_eq!(zone_of(2.5, &z), Zone::Slow);
        assert_eq!(zone_of(0.5, &z), Zone::Stop);
        assert_eq!(zone_of(-0.2, &z), Zone::Stop);
    }

    #[test]
    fn gaps_are_sorted_by_position() {
        let g = gaps_m(&[at(9.0), at(2.0)]);
        assert_eq!(g.len(), 1);
        assert!((g[0] - (7.0 - truck_len_m())).abs() < 1e-4);
        assert!(overlapping(&[at(4.0), at(4.5)]));
        assert!(!overlapping(&[at(2.0), at(9.0)]));
    }

    #[test]
    fn two_bridges_share_one_floor_and_have_unique_ids() {
        let l = CraneLayout::default();
        let s = build(&l, &[at(2.0), at(9.0)], &ZoneLayout::default());
        let mut ids: Vec<_> = s.items.iter().map(|i| i.id).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n, "item ids must be unique");
        let one = crane::build(&l, &at(2.0));
        let floors = |s: &Scene| s.items.iter().filter(|i| i.id.raw == 1).count();
        assert_eq!(floors(&s), 1);
        // Two machines: the second adds as many items as the first, plus zones.
        assert!(s.items.len() > one.items.len());
        assert_eq!(
            crane_of(shift(ItemId::new(ItemKind::Other, 5), 2 * CRANE_ID_STRIDE)),
            Some(1)
        );
    }

    #[test]
    fn zones_appear_only_with_two_cranes_and_light_up() {
        let l = CraneLayout::default();
        let z = ZoneLayout::default();
        let zones = |s: &Scene| s.items.iter().filter(|i| i.label.is_some()).count();
        assert_eq!(zones(&build(&l, &[at(2.0)], &z)), 0);
        let far = build(&l, &[at(2.0), at(11.0)], &z);
        let near = build(&l, &[at(2.0), at(5.0)], &z);
        assert!(zones(&far) > 0);
        let tint_of = |s: &Scene| {
            s.items
                .iter()
                .find(|i| i.label.as_deref() == Some("Stop zone (estimate)"))
                .and_then(|i| i.tint)
        };
        let near_stop = build(&l, &[at(2.0), at(3.5)], &z);
        assert_ne!(tint_of(&far), tint_of(&near_stop));
        assert!(zones(&near) > 0);
    }

    #[test]
    fn only_the_lit_zone_keeps_its_label() {
        let l = CraneLayout::default();
        let z = ZoneLayout::default();
        let named = |s: &Scene, text: &str| {
            s.items
                .iter()
                .filter(|i| i.label.as_deref() == Some(text))
                .count()
        };
        let clear = build_lit(&l, &[at(2.0), at(11.0)], &z, None);
        assert!(named(&clear, "Slow-down zone (estimate)") > 0);
        assert!(named(&clear, "Stop zone (estimate)") > 0);
        let stop = build_lit(&l, &[at(2.0), at(11.0)], &z, Some(Zone::Stop));
        assert_eq!(named(&stop, "Slow-down zone (estimate)"), 0);
        assert!(named(&stop, "Stop zone (estimate)") > 0);
        let slow = build_lit(&l, &[at(2.0), at(11.0)], &z, Some(Zone::Slow));
        assert_eq!(named(&slow, "Stop zone (estimate)"), 0);
        assert!(named(&slow, "Slow-down zone (estimate)") > 0);
    }
}
