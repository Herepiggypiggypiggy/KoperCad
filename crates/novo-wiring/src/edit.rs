//! Schematic edits: placing, wiring, moving, deleting and renaming.
//!
//! Each function runs inside a [`Tx`], so the caller decides what one undo
//! step is (one gesture, one undo step: DESIGN.md §2). Everything goes
//! through the `novo-core` edit API; nothing here touches the model
//! directly.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{
    AnyId, Device, DeviceId, DeviceKind, DeviceTag, Direction, Endpoint, JunctionId, ModelError,
    PageId, PinRef, Placement, Point, PotentialId, PotentialKind, Project, Result, Rotation,
    SymbolId, SymbolInstance, SymbolRole, Terminal, TerminalId, TerminalKind, Tx, Wire, WireId,
};
use novo_symbols::Symbol;

use crate::catalog::{SymbolClass, classify, model_groups, model_pins};
use crate::feed_name;
use crate::geometry::{
    self, EPS, Target, arc_position, endpoint_direction, locate_on_polyline, route, simplify,
    wire_points, wires_through,
};
use crate::naming::{
    Numbering, child_pin_names, complete_tag, new_device_tag, new_device_tag_at, page_structure,
};
use crate::overlap::{Refusal, plan_route, route_refusal};

mod connect;
mod delete;
mod draw;
mod facing;
mod fanout;
mod labels;
mod parts;
mod place;
mod poles;
mod snap;
mod strips;
mod swap;
mod transform;

use self::connect::is_free;
pub use self::connect::*;
use self::delete::reroute_with;
pub use self::delete::*;
use self::draw::pin_wires;
pub use self::draw::*;
#[cfg(test)]
use self::facing::segments_touch;
pub use self::facing::*;
pub use self::fanout::*;
pub use self::labels::*;
pub use self::parts::*;
pub use self::place::*;
pub use self::poles::*;
pub use self::snap::*;
use self::strips::drawn_before_the_strip;
use self::strips::next_interruption_name;
use self::strips::strip_exists;
use self::strips::strip_for;
pub use self::strips::*;
pub use self::swap::*;
use self::transform::check_kept;
pub use self::transform::*;

#[cfg(test)]
mod tests {
    #[test]
    fn a_dragged_part_never_leaves_a_slanted_stretch_on_an_orthogonal_wire() {
        let p = |x: f64, y: f64| Point::new(x, y);
        let routes: Vec<(Point, Vec<Point>, Point)> = vec![
            (p(0.0, 0.0), vec![p(0.0, 20.0)], p(40.0, 20.0)),
            (
                p(0.0, 0.0),
                vec![p(0.0, 20.0), p(40.0, 20.0)],
                p(40.0, 50.0),
            ),
            (
                p(0.0, 0.0),
                vec![p(0.0, 10.0), p(30.0, 10.0), p(30.0, 40.0), p(60.0, 40.0)],
                p(60.0, 70.0),
            ),
            (p(0.0, 0.0), vec![p(25.0, 0.0)], p(25.0, 30.0)),
            (p(0.0, 0.0), vec![], p(30.0, 0.0)),
        ];
        let aligned = |u: Point, v: Point| (u.x - v.x).abs() < 1e-6 || (u.y - v.y).abs() < 1e-6;
        for (a, route, b) in routes {
            let mut kinds: Vec<PartKind> = (0..route.len()).map(PartKind::Corner).collect();
            kinds.extend((0..=route.len()).map(PartKind::Segment));
            for kind in kinds {
                for dx in [-15.0, -5.0, 0.0, 5.0, 20.0] {
                    for dy in [-15.0, -5.0, 0.0, 5.0, 20.0] {
                        let moved = moved_route(a, &route, b, kind, p(dx, dy), false);
                        let mut pts = vec![a];
                        pts.extend(moved.iter().copied());
                        pts.push(b);
                        assert!(
                            pts.windows(2).all(|s| aligned(s[0], s[1])),
                            "{kind:?} by ({dx}, {dy}) on {route:?} gave {pts:?}"
                        );
                    }
                }
            }
        }
    }

    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn a_line_blocks_only_where_a_drawn_segment_meets_it() {
        let wire = (p(10.0, 0.0), p(10.0, 100.0));
        // Crossing, touching and running along block.
        assert!(segments_touch(wire.0, wire.1, p(0.0, 50.0), p(20.0, 50.0)));
        assert!(segments_touch(wire.0, wire.1, p(10.0, 50.0), p(30.0, 50.0)));
        assert!(segments_touch(wire.0, wire.1, p(10.0, 20.0), p(10.0, 60.0)));
        // A line beside it, or short of it, or past its end does not (the
        // empty corner of a bounding box).
        assert!(!segments_touch(
            wire.0,
            wire.1,
            p(12.0, 0.0),
            p(12.0, 100.0)
        ));
        assert!(!segments_touch(
            wire.0,
            wire.1,
            p(12.0, 50.0),
            p(30.0, 50.0)
        ));
        assert!(!segments_touch(
            wire.0,
            wire.1,
            p(0.0, 120.0),
            p(20.0, 120.0)
        ));
    }
}
