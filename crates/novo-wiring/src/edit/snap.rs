//! Putting symbols, junctions and the corners of their wires on the grid.
//!
//! The connection points of every library symbol lie on the connection grid
//! (`novo_symbols::GRID`), so a symbol whose origin is on the grid has all its
//! pins on it. A symbol whose origin is not (a macro drawn by hand at odd
//! coordinates, a project from an older version, a move that only added a
//! multiple of the grid to an off-grid spot) has pins that miss every wire
//! and every facing pin by a fraction of a millimetre: auto-connect finds
//! nothing and a wire between two such parts gets a small dog leg.

use super::*;

/// What [`snap_to_grid`] changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Snapped {
    pub symbols: usize,
    pub junctions: usize,
    /// Wires whose corners or open ends moved onto the grid, or that were
    /// drawn again because snapping would have left a slanted stretch.
    pub wires: usize,
}

impl Snapped {
    /// Nothing was off the grid.
    pub fn is_empty(&self) -> bool {
        *self == Snapped::default()
    }

    /// Objects moved (symbols and junctions).
    pub fn parts(&self) -> usize {
        self.symbols + self.junctions
    }
}

fn off(v: f64, grid: f64) -> bool {
    ((v / grid).round() * grid - v).abs() > EPS
}

fn off_point(p: Point, grid: f64) -> bool {
    off(p.x, grid) || off(p.y, grid)
}

fn slanted(points: &[Point]) -> usize {
    points
        .windows(2)
        .filter(|w| (w[0].x - w[1].x).abs() > EPS && (w[0].y - w[1].y).abs() > EPS)
        .count()
}

/// Whether anything in `ids` (symbols, junctions, the corners and open ends
/// of wires) is off `grid`.
pub fn off_grid_count(project: &Project, ids: &[AnyId], grid: f64) -> usize {
    if grid <= 0.0 {
        return 0;
    }
    ids.iter()
        .filter(|id| match **id {
            AnyId::Symbol(s) => project
                .symbol(s)
                .is_some_and(|s| off_point(s.placement.origin, grid)),
            AnyId::Junction(j) => project
                .junction(j)
                .is_some_and(|j| off_point(j.position, grid)),
            AnyId::Wire(w) => project.wire(w).is_some_and(|w| {
                w.route.iter().any(|p| off_point(*p, grid))
                    || w.ends()
                        .iter()
                        .any(|e| matches!(e, Endpoint::Free { at } if off_point(*at, grid)))
            }),
            _ => false,
        })
        .count()
}

/// Every symbol, junction and wire on `page`, as ids.
pub fn page_items(project: &Project, page: PageId) -> Vec<AnyId> {
    let c = project.page_contents(page);
    c.symbols
        .into_iter()
        .map(AnyId::from)
        .chain(c.junctions.into_iter().map(AnyId::from))
        .chain(c.wires.into_iter().map(AnyId::from))
        .collect()
}

/// Puts the symbols and junctions in `ids` on `grid`, each by its own
/// correction, and takes their wires along: the corners of a wire and its
/// open ends are snapped with the same rule (so a corner that lined up with a
/// pin still does), and a wire that would be left with a slanted stretch is
/// routed again. Selected wires have their own corners and open ends snapped
/// too. Wires keep their ends; nothing new connects here, so callers that
/// want facing pins joined finish with [`settle`].
///
/// A grid of zero or less changes nothing. Returns what moved.
pub fn snap_to_grid(tx: &mut Tx<'_>, ids: &[AnyId], grid: f64) -> Result<Snapped> {
    let mut done = Snapped::default();
    if grid <= 0.0 {
        return Ok(done);
    }
    let mut symbols: BTreeSet<SymbolId> = BTreeSet::new();
    let mut junctions: BTreeSet<JunctionId> = BTreeSet::new();
    let mut wires: BTreeSet<WireId> = BTreeSet::new();
    for id in ids {
        match *id {
            AnyId::Symbol(s) => {
                symbols.insert(s);
            }
            AnyId::Junction(j) => {
                junctions.insert(j);
            }
            AnyId::Wire(w) => {
                wires.insert(w);
            }
            _ => {}
        }
    }
    let symbol_moves: Vec<(SymbolId, Point)> = symbols
        .iter()
        .filter_map(|&s| tx.project().symbol(s).map(|sym| (s, sym.placement.origin)))
        .filter(|(_, o)| off_point(*o, grid))
        .collect();
    let junction_moves: Vec<(JunctionId, Point)> = junctions
        .iter()
        .filter_map(|&j| tx.project().junction(j).map(|j2| (j, j2.position)))
        .filter(|(_, p)| off_point(*p, grid))
        .collect();
    // Wires that touch a moved part follow it.
    let moved_s: BTreeSet<SymbolId> = symbol_moves.iter().map(|m| m.0).collect();
    let moved_j: BTreeSet<JunctionId> = junction_moves.iter().map(|m| m.0).collect();
    for w in tx.project().wires() {
        let touches = w.ends().iter().any(|e| match *e {
            Endpoint::Pin { symbol, .. } => moved_s.contains(&symbol),
            Endpoint::Junction { junction } => moved_j.contains(&junction),
            Endpoint::Free { .. } => false,
        });
        if touches {
            wires.insert(w.id);
        }
    }
    // The shape of every affected wire before anything moves.
    let before: BTreeMap<WireId, usize> = wires
        .iter()
        .filter_map(|&w| wire_points(tx.project(), w).map(|p| (w, slanted(&p))))
        .collect();

    for &(s, o) in &symbol_moves {
        let at = geometry::snap(o, grid);
        tx.update::<SymbolInstance>(s, |sym| sym.placement.origin = at)?;
    }
    for &(j, p) in &junction_moves {
        let at = geometry::snap(p, grid);
        tx.update::<novo_core::Junction>(j, |junction| junction.position = at)?;
    }
    done.symbols = symbol_moves.len();
    done.junctions = junction_moves.len();

    for (&wire, &slants_before) in &before {
        let Some(w) = tx.project().wire(wire) else {
            continue;
        };
        let changes = w.route.iter().any(|p| off_point(*p, grid))
            || w.ends()
                .iter()
                .any(|e| matches!(e, Endpoint::Free { at } if off_point(*at, grid)));
        let touched = w.ends().iter().any(|e| match *e {
            Endpoint::Pin { symbol, .. } => moved_s.contains(&symbol),
            Endpoint::Junction { junction } => moved_j.contains(&junction),
            Endpoint::Free { .. } => false,
        });
        if !changes && !touched {
            continue;
        }
        if changes {
            tx.update::<Wire>(wire, |w| {
                for p in &mut w.route {
                    *p = geometry::snap(*p, grid);
                }
                for e in [&mut w.from, &mut w.to] {
                    if let Endpoint::Free { at } = e {
                        *at = geometry::snap(*at, grid);
                    }
                }
            })?;
        }
        let after = wire_points(tx.project(), wire).map_or(0, |p| slanted(&p));
        if after > slants_before {
            reroute_with(tx, wire, false)?;
        }
        done.wires += 1;
    }
    // A snapped part that now sits on an open wire end owns it.
    let pages: BTreeSet<PageId> = symbol_moves
        .iter()
        .filter_map(|m| tx.project().symbol(m.0).map(|s| s.page))
        .chain(
            junction_moves
                .iter()
                .filter_map(|m| tx.project().junction(m.0).map(|j| j.page)),
        )
        .collect();
    for page in pages {
        join_coincident(tx, page)?;
    }
    Ok(done)
}
