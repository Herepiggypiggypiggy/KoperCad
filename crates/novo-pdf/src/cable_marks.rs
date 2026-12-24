//! The cable mark on paper: one thin line across the cores of a cable.
//!
//! The canvas lays a faint sheath along every core. Black ink cannot be
//! faint, so a sheath prints as a bar over the wire. The page carries the
//! usual mark instead, near one end of the cores, where it leaves the wire
//! numbers and the cable tag (both mid-wire) clear.

use novo_canvas::{Color, Primitive, Shape, Stroke, Vec2};

/// How far the line reaches past its outer cores, in mm.
const OVERHANG: f32 = 1.5;
/// Cores further apart than this get a line each, in mm.
const MAX_GAP: f32 = 24.0;
/// How far along the shared run the line sits, at most, in mm.
const INSET: f32 = 6.0;

/// The longest straight run of a wire: `across` is its fixed coordinate,
/// `lo..hi` the range it covers along the other one.
#[derive(Clone, Copy, Debug)]
struct Run {
    vertical: bool,
    across: f32,
    lo: f32,
    hi: f32,
}

fn runs(points: &[Vec2]) -> impl Iterator<Item = Run> + '_ {
    points.windows(2).filter_map(|w| {
        let (a, b) = (w[0], w[1]);
        let vertical = (a.x - b.x).abs() < 0.01;
        if !vertical && (a.y - b.y).abs() >= 0.01 {
            return None;
        }
        let (across, p, q) = if vertical {
            (a.x, a.y, b.y)
        } else {
            (a.y, a.x, b.x)
        };
        Some(Run {
            vertical,
            across,
            lo: p.min(q),
            hi: p.max(q),
        })
    })
}

/// The mark lines of a page. `cores` are the wires that belong to a cable,
/// keyed by it; `others` every other wire, which a line never crosses.
pub(crate) fn cable_marks(
    cores: &[(u64, Vec<Vec2>)],
    others: &[Vec<Vec2>],
    color: Color,
) -> Vec<Primitive> {
    let mut longest: Vec<(u64, Run)> = cores
        .iter()
        .filter_map(|(cable, pts)| {
            runs(pts)
                .max_by(|a, b| (a.hi - a.lo).total_cmp(&(b.hi - b.lo)))
                .map(|r| (*cable, r))
        })
        .collect();
    longest.sort_by(|(c, a), (d, b)| {
        (c, a.vertical)
            .cmp(&(d, b.vertical))
            .then(a.across.total_cmp(&b.across))
    });
    let other: Vec<Run> = others.iter().flat_map(|p| runs(p)).collect();

    // A group shares a cable and a direction, its runs overlap, and no
    // other wire runs between two neighbours.
    let mut groups: Vec<(u64, bool, f32, f32, f32, f32)> = Vec::new();
    for (cable, r) in longest {
        if let Some((c, v, _, last, lo, hi)) = groups.last_mut()
            && *c == cable
            && *v == r.vertical
            && r.across - *last <= MAX_GAP
            && r.lo.max(*lo) < r.hi.min(*hi)
            && !other.iter().any(|o| {
                o.vertical == r.vertical
                    && o.across > *last + 0.01
                    && o.across < r.across - 0.01
                    && o.lo < r.hi.min(*hi)
                    && o.hi > r.lo.max(*lo)
            })
        {
            *last = r.across;
            *lo = lo.max(r.lo);
            *hi = hi.min(r.hi);
            continue;
        }
        groups.push((cable, r.vertical, r.across, r.across, r.lo, r.hi));
    }

    groups
        .into_iter()
        .map(|(_, vertical, first, last, lo, hi)| {
            let at = lo + ((hi - lo) * 0.2).min(INSET);
            let (a, b) = (first - OVERHANG, last + OVERHANG);
            let points = if vertical {
                vec![Vec2::new(a, at), Vec2::new(b, at)]
            } else {
                vec![Vec2::new(at, a), Vec2::new(at, b)]
            };
            Primitive::stroked(Shape::polyline(points, false), Stroke::world(0.25, color))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wire(x: f32) -> Vec<Vec2> {
        vec![Vec2::new(x, 0.0), Vec2::new(x, 40.0)]
    }

    fn lines(cores: &[(u64, Vec<Vec2>)], others: &[Vec<Vec2>]) -> Vec<(Vec2, Vec2)> {
        cable_marks(cores, others, Color::BLACK)
            .into_iter()
            .map(|p| match p.shape {
                Shape::Polyline { points, .. } => (points[0], points[1]),
                other => panic!("not a line: {other:?}"),
            })
            .collect()
    }

    #[test]
    fn one_line_crosses_the_cores_of_a_cable_near_their_start() {
        let cores = [(1, wire(10.0)), (1, wire(18.0)), (1, wire(26.0))];
        assert_eq!(
            lines(&cores, &[]),
            [(Vec2::new(8.5, 6.0), Vec2::new(27.5, 6.0))]
        );
    }

    #[test]
    fn the_line_never_crosses_a_wire_outside_the_cable() {
        let cores = [(1, wire(10.0)), (1, wire(26.0))];
        assert_eq!(lines(&cores, &[wire(18.0)]).len(), 2);
        // Two cables side by side keep their own lines.
        let cores = [(1, wire(10.0)), (2, wire(18.0))];
        assert_eq!(lines(&cores, &[]).len(), 2);
    }
}
