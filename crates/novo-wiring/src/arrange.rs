//! Lining up and spreading selected symbols on a page. What is wired to them follows.
//!
//! Symbols are lined up on their connection line (the pins), not on the edge of their artwork: a
//! contact over a coil is in line when the wire between them is straight.

use novo_core::{AnyId, Point, Project, Result, SymbolId, Tx};

use crate::edit::{self, Transform};

/// How to arrange a selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrange {
    /// One above the other: the same `x`, that of the topmost.
    Column,
    /// Side by side: the same `y`, that of the leftmost.
    Row,
    /// Everything at the `x` of the leftmost.
    Left,
    /// Everything at the `x` halfway between the outer ones.
    Centre,
    /// Everything at the `x` of the rightmost.
    Right,
    /// Everything at the `y` of the topmost.
    Top,
    /// Everything at the `y` halfway between the outer ones.
    Middle,
    /// Everything at the `y` of the lowest.
    Bottom,
    /// The same distance across between neighbours; the outer ones stay.
    SpreadAcross,
    /// The same distance down between neighbours; the outer ones stay.
    SpreadDown,
}

impl Arrange {
    /// How many symbols it takes.
    pub fn least(self) -> usize {
        match self {
            Arrange::SpreadAcross | Arrange::SpreadDown => 3,
            _ => 2,
        }
    }
}

/// The point a symbol is lined up on: its first pin, or its origin without pins.
fn line_point(project: &Project, id: SymbolId) -> Option<Point> {
    let s = project.symbol(id)?;
    Some(s.pin_position(0).unwrap_or(s.placement.origin))
}

/// How far each symbol of `items` moves; those that stay are left out. `grid` rounds the places
/// of a spread, so what was on the grid stays on it.
pub fn moves(
    project: &Project,
    items: &[AnyId],
    how: Arrange,
    grid: f64,
) -> Vec<(SymbolId, Point)> {
    let mut at: Vec<(SymbolId, Point)> = items
        .iter()
        .filter_map(|id| match *id {
            AnyId::Symbol(s) => Some((s, line_point(project, s)?)),
            _ => None,
        })
        .collect();
    if at.len() < how.least() {
        return Vec::new();
    }
    let across = matches!(
        how,
        Arrange::Row | Arrange::SpreadAcross | Arrange::Left | Arrange::Centre | Arrange::Right
    );
    let key = |p: &Point| if across { (p.x, p.y) } else { (p.y, p.x) };
    at.sort_by(|a, b| {
        let (a, b) = (key(&a.1), key(&b.1));
        a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
    });
    let first = at[0].1;
    let last = at[at.len() - 1].1;
    let count = (at.len() - 1) as f64;
    let round = |v: f64| {
        if grid > 0.0 {
            (v / grid).round() * grid
        } else {
            v
        }
    };
    at.iter()
        .enumerate()
        .map(|(i, (id, p))| {
            let step = i as f64 / count;
            let by = match how {
                Arrange::Column => Point::new(first.x - p.x, 0.0),
                Arrange::Row => Point::new(0.0, first.y - p.y),
                Arrange::Left => Point::new(first.x - p.x, 0.0),
                Arrange::Right => Point::new(last.x - p.x, 0.0),
                Arrange::Top => Point::new(0.0, first.y - p.y),
                Arrange::Bottom => Point::new(0.0, last.y - p.y),
                // The line in the middle is a grid step from an outer one, and shared by all.
                Arrange::Centre => Point::new(first.x + round((last.x - first.x) / 2.0) - p.x, 0.0),
                Arrange::Middle => Point::new(0.0, first.y + round((last.y - first.y) / 2.0) - p.y),
                // The move is rounded and not the place: a pin off the grid keeps its offset.
                Arrange::SpreadAcross => {
                    Point::new(round(first.x + (last.x - first.x) * step - p.x), 0.0)
                }
                Arrange::SpreadDown => {
                    Point::new(0.0, round(first.y + (last.y - first.y) * step - p.y))
                }
            };
            (*id, by)
        })
        .filter(|(_, by)| by.x.abs() > 1e-9 || by.y.abs() > 1e-9)
        .collect()
}

/// Arranges the symbols among `items`; how many moved. The wires follow.
pub fn arrange(tx: &mut Tx<'_>, items: &[AnyId], how: Arrange, grid: f64) -> Result<usize> {
    let moves = moves(tx.project(), items, how, grid);
    for (id, by) in &moves {
        edit::transform(tx, &[(*id).into()], Transform::Move(*by))?;
    }
    Ok(moves.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;
    use crate::edit::{PlaceOptions, place};
    use novo_core::{Document, Placement};

    fn drawn(at: &[(f64, f64)]) -> (Document, Vec<AnyId>) {
        let c = Catalog::builtin();
        let coil = c.get("iec/coils/relay").unwrap().clone();
        let mut doc = Document::new(Project::new("P"));
        let (ids, _) = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                at.iter()
                    .map(|&(x, y)| {
                        let at = Placement::at(Point::new(x, y));
                        place(tx, page, &coil, at, &PlaceOptions::default()).map(AnyId::from)
                    })
                    .collect::<Result<Vec<_>>>()
            })
            .unwrap();
        (doc, ids)
    }

    fn origins(doc: &Document, ids: &[AnyId]) -> Vec<(f64, f64)> {
        ids.iter()
            .map(|id| match id {
                AnyId::Symbol(s) => {
                    let o = doc.project().symbol(*s).unwrap().placement.origin;
                    (o.x, o.y)
                }
                _ => unreachable!(),
            })
            .collect()
    }

    #[test]
    fn a_column_takes_the_line_of_the_topmost() {
        let (mut doc, ids) = drawn(&[(64.0, 120.0), (60.0, 60.0), (72.0, 180.0)]);
        doc.transact("a", |tx| arrange(tx, &ids, Arrange::Column, 4.0))
            .unwrap();
        assert_eq!(
            origins(&doc, &ids),
            [(60.0, 120.0), (60.0, 60.0), (60.0, 180.0)]
        );
    }

    #[test]
    fn a_row_takes_the_height_of_the_leftmost() {
        let (mut doc, ids) = drawn(&[(100.0, 64.0), (60.0, 60.0)]);
        doc.transact("a", |tx| arrange(tx, &ids, Arrange::Row, 4.0))
            .unwrap();
        assert_eq!(origins(&doc, &ids), [(100.0, 60.0), (60.0, 60.0)]);
    }

    #[test]
    fn an_edge_or_the_middle_is_taken_by_all() {
        let at = [(100.0, 64.0), (60.0, 120.0), (80.0, 60.0)];
        for (how, across, to) in [
            (Arrange::Left, true, 60.0),
            (Arrange::Centre, true, 80.0),
            (Arrange::Right, true, 100.0),
            (Arrange::Top, false, 60.0),
            // Halfway is 90; the nearest place on the grid of the top one is 92.
            (Arrange::Middle, false, 92.0),
            (Arrange::Bottom, false, 120.0),
        ] {
            let (mut doc, ids) = drawn(&at);
            doc.transact("a", |tx| arrange(tx, &ids, how, 4.0)).unwrap();
            let want = at.map(|(x, y)| if across { (to, y) } else { (x, to) });
            assert_eq!(origins(&doc, &ids), want, "{how:?}");
        }
    }

    #[test]
    fn a_spread_keeps_the_outer_ones_and_the_grid() {
        let (mut doc, ids) = drawn(&[(40.0, 60.0), (60.0, 60.0), (80.0, 60.0), (200.0, 60.0)]);
        doc.transact("a", |tx| arrange(tx, &ids, Arrange::SpreadAcross, 4.0))
            .unwrap();
        let x: Vec<f64> = origins(&doc, &ids).iter().map(|p| p.0).collect();
        assert_eq!((x[0], x[3]), (40.0, 200.0));
        assert!(x.iter().all(|x| (x / 4.0).fract().abs() < 1e-9), "{x:?}");
        assert!(
            (x[1] - 93.3).abs() <= 2.0 && (x[2] - 146.7).abs() <= 2.0,
            "{x:?}"
        );
    }

    #[test]
    fn too_few_symbols_change_nothing() {
        let (doc, ids) = drawn(&[(40.0, 60.0), (64.0, 80.0)]);
        assert!(moves(doc.project(), &ids, Arrange::SpreadDown, 4.0).is_empty());
        assert!(moves(doc.project(), &ids[..1], Arrange::Row, 4.0).is_empty());
    }
}
