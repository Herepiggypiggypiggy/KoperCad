//! Guide lines while a symbol is in hand: which of its pins stands straight above or below a pin
//! that is already drawn (so the wire between them is one line), and how far the next symbol in
//! the row is, with a sign when the gap is the same as the one beside it.

use std::collections::BTreeSet;

use super::*;

/// More symbols than this in hand are a block: lines on all of them would say nothing.
const MOST_IN_HAND: usize = 24;
/// Two places this close are the same, mm.
const SAME_MM: f64 = 0.01;

/// A line from what is in hand to what it lines up with.
#[derive(Debug, Clone, PartialEq)]
pub struct Guide {
    pub from: Point,
    pub to: Point,
    /// The distance to the next symbol in the row, mm; `None` on a line between pins.
    pub gap_mm: Option<f64>,
    /// The gap is the same as the next one in the row.
    pub equal: bool,
}

/// The guides for `ghosts` over `page`. `moving` is what they are the ghosts of.
pub fn guides(
    project: &novo_core::Project,
    page: PageId,
    ghosts: &[SymbolInstance],
    moving: &[AnyId],
) -> Vec<Guide> {
    if ghosts.is_empty() || ghosts.len() > MOST_IN_HAND {
        return Vec::new();
    }
    let still: Vec<&SymbolInstance> = project
        .symbols()
        .filter(|s| s.page == page && !moving.contains(&AnyId::Symbol(s.id)))
        .collect();
    let mut out = pin_guides(ghosts, &still);
    out.extend(row_guides(ghosts, &still));
    out
}

fn pins(symbol: &SymbolInstance) -> impl Iterator<Item = Point> + '_ {
    (0..symbol.pins.len() as u16).filter_map(|i| symbol.pin_position(i))
}

/// For each pin in hand the nearest drawn pin straight above and straight below it. Of the pins of
/// the hand in one column only the outer ones count.
fn pin_guides(ghosts: &[SymbolInstance], still: &[&SymbolInstance]) -> Vec<Guide> {
    let ours: Vec<Point> = ghosts.iter().flat_map(pins).collect();
    let theirs: Vec<Point> = still.iter().flat_map(|s| pins(s)).collect();
    let mut out = Vec::new();
    let mut done = BTreeSet::new();
    for p in &ours {
        // One column once: a hundredth of a millimetre is as fine as places are.
        if !done.insert((p.x / SAME_MM).round() as i64) {
            continue;
        }
        let column = |points: &[Point]| -> Vec<f64> {
            points
                .iter()
                .filter(|q| (q.x - p.x).abs() < SAME_MM)
                .map(|q| q.y)
                .collect()
        };
        let mine = column(&ours);
        let (top, bottom) = (
            mine.iter().copied().fold(f64::INFINITY, f64::min),
            mine.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        );
        let drawn = column(&theirs);
        let above = drawn
            .iter()
            .copied()
            .filter(|y| *y < top - SAME_MM)
            .max_by(f64::total_cmp);
        let below = drawn
            .iter()
            .copied()
            .filter(|y| *y > bottom + SAME_MM)
            .min_by(f64::total_cmp);
        for (from, to) in [(top, above), (bottom, below)] {
            if let Some(to) = to {
                out.push(Guide {
                    from: Point::new(p.x, from),
                    to: Point::new(p.x, to),
                    gap_mm: None,
                    equal: false,
                });
            }
        }
    }
    out
}

/// For the outer symbols in hand the next symbol in the same row, on each side.
fn row_guides(ghosts: &[SymbolInstance], still: &[&SymbolInstance]) -> Vec<Guide> {
    let mut out = Vec::new();
    for (sign, in_hand) in [
        (
            -1.0,
            ghosts
                .iter()
                .min_by(|a, b| a.placement.origin.x.total_cmp(&b.placement.origin.x)),
        ),
        (
            1.0,
            ghosts
                .iter()
                .max_by(|a, b| a.placement.origin.x.total_cmp(&b.placement.origin.x)),
        ),
    ] {
        let Some(at) = in_hand.map(|s| s.placement.origin) else {
            continue;
        };
        // How far away the others in the row are, on this side.
        let mut away: Vec<f64> = still
            .iter()
            .map(|s| s.placement.origin)
            .filter(|o| (o.y - at.y).abs() < SAME_MM)
            .map(|o| (o.x - at.x) * sign)
            .filter(|d| *d > SAME_MM)
            .collect();
        away.sort_by(f64::total_cmp);
        away.dedup_by(|a, b| (*a - *b).abs() < SAME_MM);
        if let Some(gap) = away.first().copied() {
            out.push(Guide {
                from: at,
                to: Point::new(at.x + sign * gap, at.y),
                gap_mm: Some(gap),
                equal: away
                    .get(1)
                    .is_some_and(|next| (next - 2.0 * gap).abs() < SAME_MM),
            });
        }
    }
    // Between two symbols the gaps can be equal to each other.
    if let [left, right] = out.as_mut_slice()
        && let (Some(a), Some(b)) = (left.gap_mm, right.gap_mm)
        && (a - b).abs() < SAME_MM
    {
        left.equal = true;
        right.equal = true;
    }
    out
}
