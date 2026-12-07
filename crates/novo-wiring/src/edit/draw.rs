//! Drawing a wire: targets, refusals, bends.

use super::*;

/// Resolves a wire end: a pin or junction as is, a point on a wire by
/// splitting it there (a T-junction with no question asked).
pub fn resolve_target(tx: &mut Tx<'_>, page: PageId, target: Target) -> Result<Endpoint> {
    match target {
        Target::Endpoint(end, _) => Ok(end),
        Target::Wire(wire, at) => {
            if let Some(j) = geometry::junction_at(tx.project(), page, at) {
                return Ok(Endpoint::junction(j));
            }
            // The wire may have been split since the target was taken.
            let wire = if tx.project().wire(wire).is_some()
                && wires_through(tx.project(), page, at)
                    .iter()
                    .any(|(w, _)| *w == wire)
            {
                wire
            } else {
                wires_through(tx.project(), page, at)
                    .first()
                    .map(|(w, _)| *w)
                    .ok_or(ModelError::NotFound(wire.into()))?
            };
            let (junction, _) = tx.split_wire(wire, at)?;
            Ok(Endpoint::junction(junction))
        }
    }
}

/// The potentials the net at `end` carries.
pub(crate) fn potentials_at(project: &Project, end: Endpoint) -> Vec<PotentialId> {
    let netlist = project.netlist();
    netlist
        .net_of(end)
        .map(|n| netlist.net(n).potentials.clone())
        .unwrap_or_default()
}

/// The motor windings (symbol, winding number) one net reaches.
type Windings = Vec<(SymbolId, u16)>;

/// What the two nets a new wire joins held before it: their potentials and
/// the motor windings (`U1`, `V1`, `W1`) on each. `same` is set when both
/// ends were on one net already, so the wire joins nothing.
pub(crate) struct NetsBefore {
    potentials: (Vec<PotentialId>, Vec<PotentialId>),
    windings: (Windings, Windings),
    same: bool,
}

impl NetsBefore {
    pub(crate) fn of(project: &Project, from: Endpoint, to: Endpoint) -> NetsBefore {
        let netlist = project.netlist();
        NetsBefore {
            potentials: (potentials_at(project, from), potentials_at(project, to)),
            windings: (windings_at(project, from), windings_at(project, to)),
            same: netlist
                .net_of(from)
                .zip(netlist.net_of(to))
                .is_some_and(|(a, b)| a == b),
        }
    }
}

/// The motor winding pins (`U1`, `V1`, `W1`) on the net at `end`.
fn windings_at(project: &Project, end: Endpoint) -> Vec<(SymbolId, u16)> {
    let netlist = project.netlist();
    let Some(net) = netlist.net_of(end) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for symbol in project.symbols() {
        for name in ["U1", "V1", "W1"] {
            if let Some(pin) = symbol.pin_index(name)
                && netlist.net_of(Endpoint::pin(symbol.id, pin)) == Some(net)
            {
                out.push((symbol.id, pin));
            }
        }
    }
    out
}

/// Refuses a wire that just joined two nets which each carried their own
/// potential and still carry both, or that tied two windings of one motor
/// together: that is a short between phases, never a feed renaming another
/// one.
pub(crate) fn refuse_mixed_potentials(
    project: &Project,
    from: Endpoint,
    before: &NetsBefore,
) -> Result<()> {
    if before.same {
        return Ok(());
    }
    let shorted = before.windings.0.iter().find_map(|&(s, p)| {
        before
            .windings
            .1
            .iter()
            .find(|&&(t, q)| t == s && q != p)
            .map(|&(_, q)| (s, p, q))
    });
    if let Some((symbol, p, q)) = shorted {
        let name = |pin: u16| {
            project
                .symbol(symbol)
                .and_then(|s| s.pins.get(usize::from(pin)))
                .map_or_else(|| "?".to_owned(), |pin| pin.name.clone())
        };
        let tag = project
            .symbol(symbol)
            .and_then(|s| s.device())
            .and_then(|d| project.device(d))
            .map_or_else(|| "a motor".to_owned(), |d| d.tag.to_string());
        return Err(ModelError::Refused {
            what: "Wire".into(),
            reason: format!(
                "it would join {} {} and {}, two phases of one motor: a short between phases",
                tag,
                name(p),
                name(q)
            ),
        });
    }
    let potentials = &before.potentials;
    if potentials.0.is_empty() || potentials.1.is_empty() {
        return Ok(());
    }
    let after = potentials_at(project, from);
    if after.len() < 2 {
        return Ok(());
    }
    let name = |id: &PotentialId| {
        project
            .potential(*id)
            .map_or_else(|| "?".to_owned(), |p| p.name.clone())
    };
    let names: Vec<String> = after.iter().map(name).collect();
    Err(ModelError::Refused {
        what: "Wire".into(),
        reason: format!(
            "it would join {}, which are different potentials; change the potential of one side first",
            names.join(" and ")
        ),
    })
}

/// The model error a refused route fails with, for callers that cannot use
/// [`Refusal`] as data (scripts, [`draw_wire`]). The reason names the other
/// wire by its ends and says in plain words what is wrong.
pub(crate) fn refused(r: Refusal) -> ModelError {
    refusal_error(None, r)
}

/// As [`refused`], naming the wire the refusal is about when the project is
/// at hand to label the other wire's ends.
pub(crate) fn refusal_error(project: Option<&Project>, r: Refusal) -> ModelError {
    let label = |e: Endpoint| match e {
        Endpoint::Pin { symbol, pin } => project
            .and_then(|p| {
                let s = p.symbol(symbol)?;
                let tag = s
                    .device()
                    .and_then(|d| p.device(d))
                    .map(|d| d.tag.to_string());
                Some(format!(
                    "{} pin {}",
                    tag.unwrap_or_else(|| "a symbol".into()),
                    s.pins.get(usize::from(pin))?.name
                ))
            })
            .unwrap_or_else(|| "a pin".into()),
        Endpoint::Junction { .. } => "a junction".into(),
        Endpoint::Free { .. } => "an open end".into(),
    };
    let which = project.and_then(|p| p.wire(r.other)).map_or_else(
        || "another wire".to_string(),
        |w| format!("the wire from {} to {}", label(w.from), label(w.to)),
    );
    let length = ((r.to.x - r.from.x).abs() + (r.to.y - r.from.y).abs()).round();
    ModelError::Refused {
        what: "This route".into(),
        reason: format!(
            "it would run along {which} for {length} mm. End it on that wire's side or move a corner."
        ),
    }
}

/// How a wire end on another wire's side should arrive: at right angles to
/// that wire, from the side `toward` lies on. A pin or junction keeps its
/// own exit direction. Without this a route to a point on a wire could
/// arrive along the wire and be refused as sharing its length.
fn approach_direction(
    project: &Project,
    page: PageId,
    t: Target,
    toward: Point,
) -> Option<Direction> {
    match t {
        Target::Endpoint(e, _) => endpoint_direction(project, e),
        Target::Wire(w, at) => {
            if geometry::junction_at(project, page, at).is_some() {
                return None;
            }
            let seg = wires_through(project, page, at)
                .into_iter()
                .find(|(x, _)| *x == w)
                .or_else(|| wires_through(project, page, at).into_iter().next())?
                .1;
            let pts = wire_points(project, w)?;
            let (a, b) = (*pts.get(seg)?, *pts.get(seg + 1)?);
            if (a.y - b.y).abs() < EPS {
                Some(if toward.y < at.y {
                    Direction::Up
                } else {
                    Direction::Down
                })
            } else if (a.x - b.x).abs() < EPS {
                Some(if toward.x < at.x {
                    Direction::Left
                } else {
                    Direction::Right
                })
            } else {
                None
            }
        }
    }
}

/// The wires already at a pin, other than `except`; nothing for a junction
/// or a point on a wire. Wires that leave one pin together may share their
/// first stretch (it becomes a derived junction later).
pub(super) fn pin_wires(project: &Project, end: Endpoint, except: &[WireId]) -> Vec<WireId> {
    if matches!(end, Endpoint::Pin { .. }) {
        project
            .wires_at(end)
            .filter(|w| !except.contains(w))
            .collect()
    } else {
        Vec::new()
    }
}

/// Whether drawing a wire from `start` through `corners` to `end` would be
/// refused because it shares a stretch with another wire, as data: the
/// other wire and the stretch. Read-only, for the live preview and for the
/// click handler to ask before it commits ([`draw_wire`] makes the same
/// check and fails with a model error).
pub fn check_draw(
    project: &Project,
    page: PageId,
    start: Target,
    corners: &[Point],
    end: Target,
) -> std::result::Result<(), Refusal> {
    planned_bends(project, page, start, corners, end).map(|_| ())
}

/// The bends [`draw_wire`] would give the wire, nudged clear of other wires
/// when the user placed no corners, as data. Read-only: the live preview
/// draws this instead of the unnudged default route.
pub fn planned_bends(
    project: &Project,
    page: PageId,
    start: Target,
    corners: &[Point],
    end: Target,
) -> std::result::Result<Vec<Point>, Refusal> {
    let endpoint = |t: Target| match t {
        Target::Endpoint(e, _) => Some(e),
        Target::Wire(..) => None,
    };
    let wires = |t: Target| endpoint(t).map_or_else(Vec::new, |e| pin_wires(project, e, &[]));
    plan_route(
        project,
        page,
        start.position(),
        approach_direction(project, page, start, end.position()),
        corners,
        end.position(),
        approach_direction(project, page, end, start.position()),
        &wires(start),
        &wires(end),
        &[],
    )
}

/// Draws a wire from `start` through the user's `corners` to `end`, routed
/// orthogonally with at most two bends per leg. Ends on wires become
/// T-junctions.
pub fn draw_wire(
    tx: &mut Tx<'_>,
    page: PageId,
    start: Target,
    corners: &[Point],
    end: Target,
) -> Result<WireId> {
    let (start_dir, end_dir) = {
        let project = tx.project();
        (
            approach_direction(project, page, start, end.position()),
            approach_direction(project, page, end, start.position()),
        )
    };
    let from = resolve_target(tx, page, start)?;
    let to = resolve_target(tx, page, end)?;
    let project = tx.project();
    let a = project
        .endpoint_position(from)
        .ok_or_else(|| missing(from))?;
    let b = project.endpoint_position(to).ok_or_else(|| missing(to))?;
    // Wires that leave the same pin may run together for their first stretch;
    // that case becomes a derived junction later. Everything else is checked.
    let bends = plan_route(
        project,
        page,
        a,
        start_dir,
        corners,
        b,
        end_dir,
        &pin_wires(project, from, &[]),
        &pin_wires(project, to, &[]),
        &[],
    )
    .map_err(|r| refusal_error(Some(project), r))?;
    let before = NetsBefore::of(project, from, to);
    let wire = tx.connect_on(page, from, to)?;
    if !bends.is_empty() {
        tx.update::<Wire>(wire, |w| w.route = bends)?;
    }
    join_coincident(tx, page)?;
    feed_name::retarget(tx, page)?;
    // A caller that keeps going after a refusal (examples, scripts) must not
    // be left with the refused wire.
    crate::sources::yield_on_net(tx, from)?;
    if let Err(refusal) = refuse_mixed_potentials(tx.project(), from, &before) {
        tx.remove(wire)?;
        return Err(refusal);
    }
    Ok(wire)
}

/// The error for an endpoint that has no position: it names the missing
/// symbol or junction.
pub(crate) fn missing(end: Endpoint) -> ModelError {
    match end {
        Endpoint::Pin { symbol, .. } => ModelError::NotFound(symbol.into()),
        Endpoint::Junction { junction } => ModelError::NotFound(junction.into()),
        // An open end is its own position.
        Endpoint::Free { .. } => ModelError::Refused {
            what: "Wire".into(),
            reason: "an open end has no position".into(),
        },
    }
}
