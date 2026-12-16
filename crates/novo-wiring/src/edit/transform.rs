//! Rotating and mirroring, with the wires that follow.

use super::*;

/// How to change the placement of selected objects.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Transform {
    Move(Point),
    /// A quarter turn counter-clockwise about a point.
    Rotate(Point),
    /// Mirror about the vertical line through a point.
    Mirror(Point),
}

impl Transform {
    fn point(self, p: Point) -> Point {
        match self {
            Transform::Move(d) => p + d,
            Transform::Rotate(c) => c + Rotation::R90.apply(p - c),
            Transform::Mirror(c) => Point::new(2.0 * c.x - p.x, p.y),
        }
    }

    fn placement(self, pl: Placement) -> Placement {
        match self {
            Transform::Move(_) => Placement {
                origin: self.point(pl.origin),
                ..pl
            },
            Transform::Rotate(_) => Placement {
                origin: self.point(pl.origin),
                rotation: pl.rotation.then(Rotation::R90),
                ..pl
            },
            // Reflecting a rotated symbol reverses its rotation.
            Transform::Mirror(_) => Placement {
                origin: self.point(pl.origin),
                rotation: Rotation::from_degrees(-i32::from(pl.rotation.degrees()))
                    .expect("quarter turn"),
                mirrored: !pl.mirrored,
            },
        }
    }
}

/// The point selected objects turn about: the origin of a single symbol,
/// else the centre of the selection snapped to `grid`.
pub fn pivot(project: &Project, ids: &[AnyId], grid: f64) -> Option<Point> {
    let symbols: Vec<&SymbolInstance> = ids
        .iter()
        .filter_map(|id| match id {
            AnyId::Symbol(s) => project.symbol(*s),
            _ => None,
        })
        .collect();
    if let [single] = symbols.as_slice() {
        return Some(single.placement.origin);
    }
    let mut points: Vec<Point> = Vec::new();
    for id in ids {
        match *id {
            AnyId::Symbol(s) => {
                if let Some(sym) = project.symbol(s) {
                    points.push(sym.placement.origin);
                    points.extend((0..sym.pins.len() as u16).filter_map(|i| sym.pin_position(i)));
                }
            }
            AnyId::Junction(j) => points.extend(project.junction(j).map(|j| j.position)),
            AnyId::Wire(w) => points.extend(wire_points(project, w).unwrap_or_default()),
            _ => {}
        }
    }
    if points.is_empty() {
        return None;
    }
    let (mut lo, mut hi) = (points[0], points[0]);
    for p in &points {
        lo = Point::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Point::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    Some(geometry::snap(
        Point::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0),
        grid,
    ))
}

/// Moves, turns or mirrors symbols and junctions. Wires between two
/// transformed objects keep their shape; wires with one end left behind are
/// re-routed. Nothing new connects here: callers finish with [`settle`]
/// once every step of the gesture is done.
pub fn transform(tx: &mut Tx<'_>, ids: &[AnyId], how: Transform) -> Result<()> {
    transform_with(tx, ids, how, false, false)
}

/// [`transform`] for a person's drag or key press: where no adjustment keeps
/// the moved wires clear of other wires the whole move fails and changes
/// nothing (the transaction rolls back). Scripts, AI edits, undo and redo
/// use [`transform`], which accepts the overlap for `wire.overlap` to report.
pub fn transform_interactive(tx: &mut Tx<'_>, ids: &[AnyId], how: Transform) -> Result<()> {
    transform_with(tx, ids, how, true, false)
}

/// [`transform_interactive`] for dragging devices away: the wires on the
/// moved pins stay where they are and end in the air there (open ends,
/// DESIGN.md §2), instead of stretching along. Wires between two moved
/// symbols and wires that are selected too move with them. Dropping the
/// device on a wire or on facing pins reconnects it ([`settle`]).
pub fn transform_detached(tx: &mut Tx<'_>, ids: &[AnyId], how: Transform) -> Result<()> {
    transform_with(tx, ids, how, true, true)
}

/// How many wire ends are open (in the air) on the whole project.
pub fn open_end_count(project: &Project) -> usize {
    project
        .wires()
        .flat_map(|w| w.ends())
        .filter(|e| matches!(e, Endpoint::Free { .. }))
        .count()
}

/// How many wire ends a detaching move of `ids` would leave in the air: the
/// ends on moved symbols' pins whose wire is not carried along with both
/// ends moving or selected.
pub fn detaching_ends(project: &Project, ids: &[AnyId]) -> usize {
    let symbols: BTreeSet<SymbolId> = symbols_in(ids).into_iter().collect();
    project
        .wires()
        .filter(|w| !ids.contains(&AnyId::Wire(w.id)))
        .map(|w| {
            let on_moved = |e: Endpoint| {
                matches!(e, Endpoint::Pin { symbol, .. } if symbols.contains(&symbol))
            };
            let [a, b] = w.ends();
            if on_moved(a) && on_moved(b) {
                0
            } else {
                usize::from(on_moved(a)) + usize::from(on_moved(b))
            }
        })
        .sum()
}

fn transform_with(
    tx: &mut Tx<'_>,
    ids: &[AnyId],
    how: Transform,
    refuse: bool,
    detach: bool,
) -> Result<()> {
    let mut symbols: BTreeSet<SymbolId> = BTreeSet::new();
    let mut junctions: BTreeSet<JunctionId> = BTreeSet::new();
    for id in ids {
        match *id {
            AnyId::Symbol(s) if tx.project().symbol(s).is_some() => {
                symbols.insert(s);
            }
            AnyId::Junction(j) if tx.project().junction(j).is_some() => {
                junctions.insert(j);
            }
            // A selected wire takes its junctions along; its pins stay.
            AnyId::Wire(w) => {
                if let Some(wire) = tx.project().wire(w) {
                    for end in wire.ends() {
                        if let Endpoint::Junction { junction } = end {
                            junctions.insert(junction);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    if detach {
        detach_pins(tx, ids, &symbols)?;
    }
    let moved = |e: &Endpoint| match *e {
        Endpoint::Pin { symbol, .. } => symbols.contains(&symbol),
        Endpoint::Junction { junction } => junctions.contains(&junction),
        Endpoint::Free { .. } => false,
    };
    // Wires touching anything that moves, and whether both ends move.
    let mut wires: BTreeMap<WireId, bool> = BTreeMap::new();
    for w in tx.project().wires() {
        let [a, b] = w.ends();
        if moved(&a) || moved(&b) {
            wires.insert(w.id, moved(&a) && moved(&b));
        }
    }
    for &s in &symbols {
        tx.update::<SymbolInstance>(s, |sym| sym.placement = how.placement(sym.placement))?;
    }
    for &j in &junctions {
        tx.update::<novo_core::Junction>(j, |junction| {
            junction.position = how.point(junction.position)
        })?;
    }
    // Rigidly moved wires first, so the re-routed ones and the checks all see
    // every wire where it ends up, whatever the order of the ids.
    let rigid: Vec<WireId> = wires
        .iter()
        .filter(|(_, both)| **both)
        .map(|(&w, _)| w)
        .collect();
    for &wire in &rigid {
        tx.update::<Wire>(wire, |w| {
            for p in &mut w.route {
                *p = how.point(*p);
            }
        })?;
    }
    // The wires that are routed again forget their old bends first: those lead to where the
    // node was, and would otherwise count as a stretch the first re-routed neighbour runs along
    // (so a node with three wires could never move).
    for (&wire, &both) in &wires {
        if !both {
            tx.update::<Wire>(wire, |w| w.route.clear())?;
        }
    }
    for (&wire, &both) in &wires {
        if !both {
            reroute_with(tx, wire, refuse)?;
        }
    }
    // A rigid route keeps its shape: it is checked, not adjusted. Wires that
    // moved together with it never clash with it.
    if refuse {
        for &wire in &rigid {
            check_kept(tx.project(), wire, &rigid)?;
        }
    }
    // A moved pin or junction that now sits on an open wire end owns it.
    let pages: BTreeSet<PageId> = symbols
        .iter()
        .filter_map(|&s| tx.project().symbol(s).map(|s| s.page))
        .chain(
            junctions
                .iter()
                .filter_map(|&j| tx.project().junction(j).map(|j| j.page)),
        )
        .collect();
    for page in pages {
        join_coincident(tx, page)?;
    }
    Ok(())
}

/// Frees the ends of wires on the pins of `symbols` where they are, unless
/// the wire moves with them (its other end moves too, or it is selected).
fn detach_pins(tx: &mut Tx<'_>, ids: &[AnyId], symbols: &BTreeSet<SymbolId>) -> Result<()> {
    let on_moved =
        |e: &Endpoint| matches!(e, Endpoint::Pin { symbol, .. } if symbols.contains(symbol));
    let mut todo: Vec<(WireId, Endpoint, Endpoint)> = Vec::new();
    for w in tx.project().wires() {
        let carried = ids.contains(&AnyId::Wire(w.id));
        let [a, b] = w.ends();
        let both_on = on_moved(&a) && on_moved(&b);
        if carried || both_on || !(on_moved(&a) || on_moved(&b)) {
            continue;
        }
        let free = |e: Endpoint| {
            if on_moved(&e) {
                tx.project()
                    .endpoint_position(e)
                    .map_or(e, |at| Endpoint::Free { at })
            } else {
                e
            }
        };
        todo.push((w.id, free(a), free(b)));
    }
    for (wire, from, to) in todo {
        tx.update::<Wire>(wire, |w| {
            w.from = from;
            w.to = to;
        })?;
    }
    Ok(())
}

/// Fails if wire `wire` as it now lies shares a stretch with a wire that is
/// not in `together` (the wires that moved rigidly with it).
pub(super) fn check_kept(project: &Project, wire: WireId, together: &[WireId]) -> Result<()> {
    let (Some(w), Some(points)) = (project.wire(wire), wire_points(project, wire)) else {
        return Ok(());
    };
    let (start, end) = (
        pin_wires(project, w.from, &[wire]),
        pin_wires(project, w.to, &[wire]),
    );
    match route_refusal(project, w.page, &points, together, &start, &end) {
        Some(r) => Err(refused(r)),
        None => Ok(()),
    }
}

/// Takes the bend at `index` out of a wire's route (a selected corner,
/// Delete). The wire stays at right angles, and the result always has fewer
/// corners than before:
///
/// 1. the neighbours line up: the wire runs straight between them;
/// 2. they do not: the wire is routed again between its ends (the router
///    picks the fewest bends), which may take several corners out at once
///    (a U-bend between two open ends becomes a straight wire);
/// 3. the router needs as many corners as the wire has: the delete is
///    refused with the reason, and nothing changes (a lone L-bend, a Z).
///
/// A result that would share a stretch with another wire is refused.
pub fn remove_corner(tx: &mut Tx<'_>, wire: WireId, index: usize) -> Result<()> {
    let Some(w) = tx.project().wire(wire) else {
        return Ok(());
    };
    if index >= w.route.len() {
        return Ok(());
    }
    let before = w.route.len();
    tx.update::<Wire>(wire, |w| {
        w.route.remove(index);
    })?;
    let orthogonal = wire_points(tx.project(), wire).is_some_and(|pts| {
        pts.windows(2)
            .all(|p| (p[0].x - p[1].x).abs() < EPS || (p[0].y - p[1].y).abs() < EPS)
    });
    if orthogonal {
        return check_kept(tx.project(), wire, &[wire]);
    }
    reroute_with(tx, wire, true)?;
    let after = tx.project().wire(wire).map_or(0, |w| w.route.len());
    if after >= before {
        return Err(ModelError::Refused {
            what: "This corner".into(),
            reason:
                "the wire needs it to stay at right angles. Move a pin or drag the run instead."
                    .into(),
        });
    }
    Ok(())
}
