//! Facing pins: proposals to wire them, accepting and declining.

use super::*;

/// Whether a proposal still holds: both pins exist, are free and are still
/// where the preview showed them, so the wire drawn is the line that was
/// shown.
pub fn proposal_holds(project: &Project, proposal: &FacingWire) -> bool {
    let ok = |e: Endpoint, at: Point| {
        project
            .endpoint_position(e)
            .is_some_and(|p| p.approx_eq(at, EPS))
            && is_free(project, e)
    };
    ok(proposal.from, proposal.a) && ok(proposal.to, proposal.b)
}

/// Accepts a proposed facing wire: draws it if the proposal still holds
/// ([`proposal_holds`]), and otherwise changes nothing.
pub fn accept(tx: &mut Tx<'_>, proposal: &FacingWire) -> Result<Option<WireId>> {
    if !proposal_holds(tx.project(), proposal) {
        return Ok(None);
    }
    // A facing wire is straight and the user never placed its route, but it
    // still may not run along another wire.
    // Only pin to pin proposals exist (`FacingWire`), so the page is the
    // symbol's; a non-pin start would skip the check.
    let project = tx.project();
    let page = proposal
        .from
        .as_pin()
        .and_then(|r| project.symbol(r.symbol))
        .map(|s| s.page);
    if let Some(refusal) =
        page.and_then(|page| route_refusal(project, page, &[proposal.a, proposal.b], &[], &[], &[]))
    {
        return Err(refused(refusal));
    }
    let wire = tx.connect(proposal.from, proposal.to)?;
    if let Some(page) = page {
        feed_name::retarget(tx, page)?;
    }
    Ok(Some(wire))
}

/// The drawn lines of a symbol on its page.
pub type Outline = Vec<(Point, Point)>;

/// A straight wire that placing or moving would draw between a free pin of
/// the symbol in hand and the free pin it faces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FacingWire {
    pub from: Endpoint,
    pub to: Endpoint,
    /// Where the wire would run, for the preview.
    pub a: Point,
    pub b: Point,
}

/// A facing pair that was not drawn on its own, with why.
#[derive(Debug, Clone, PartialEq)]
pub struct HeldWire {
    pub wire: FacingWire,
    /// Plain words for the status line.
    pub reason: String,
    /// `true` when the pair is unusual but possible (proposed in Ask mode),
    /// `false` when it joins different circuits (never proposed).
    pub possible: bool,
}

/// What facing pins give: wires to draw, and pairs held back.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Facing {
    pub wires: Vec<FacingWire>,
    pub held: Vec<HeldWire>,
}

/// The facing wires proposed for symbols at the placement they would get.
/// `ghosts` are symbol instances as they would be (a placement preview, or
/// moved symbols at their new place, keeping their ids); other ghosts are
/// ignored as partners. A pin that already has a wire, or that lands inside
/// a wire, gets none, and a line that would cross a wire or touch the drawn lines of another
/// symbol (`outline` gives a symbol's drawn segments on the page; empty
/// space inside its bounding box does not block) is not proposed.
///
/// This judges geometry only; [`facing_checked`] also asks what the pins are.
pub fn facing_wires(
    project: &Project,
    ghosts: &[SymbolInstance],
    outline: &dyn Fn(&SymbolInstance) -> Option<Outline>,
) -> Vec<FacingWire> {
    facing_checked(project, ghosts, outline, &|_, _, _, _| {
        crate::pinkind::Verdict::Wire
    })
    .wires
}

/// [`facing_wires`] with a judge for each pair of pins (symbol, pin index,
/// other symbol, other pin index): pairs it refuses or doubts are returned
/// in `held` and not in `wires`.
pub fn facing_checked(
    project: &Project,
    ghosts: &[SymbolInstance],
    outline: &dyn Fn(&SymbolInstance) -> Option<Outline>,
    judge: &dyn Fn(&SymbolInstance, u16, &SymbolInstance, u16) -> crate::pinkind::Verdict,
) -> Facing {
    let ignore: BTreeSet<SymbolId> = ghosts.iter().map(|g| g.id).collect();
    let mut out = Facing::default();
    for sym in ghosts {
        let page = sym.page;
        let others: Vec<SymbolId> = project
            .page_contents(page)
            .symbols
            .into_iter()
            .filter(|s| !ignore.contains(s))
            .collect();
        for pin in 0..sym.pins.len() as u16 {
            let from = Endpoint::pin(sym.id, pin);
            let (Some(p), Some(dir)) = (sym.pin_position(pin), sym.pin_direction(pin)) else {
                continue;
            };
            if !is_free(project, from) || !wires_through(project, page, p).is_empty() {
                continue;
            }
            let v = dir.vector();
            // Every pin ahead on the same line, nearest first.
            let mut ahead: Vec<(f64, Endpoint, Point, Option<novo_core::Direction>)> = Vec::new();
            for &o in &others {
                let Some(os) = project.symbol(o) else {
                    continue;
                };
                for opin in 0..os.pins.len() as u16 {
                    let Some(q) = os.pin_position(opin) else {
                        continue;
                    };
                    let d = q - p;
                    let along = d.x * v.x + d.y * v.y;
                    let across = (d.x * v.y - d.y * v.x).abs();
                    if along > EPS && across < EPS {
                        ahead.push((along, Endpoint::pin(o, opin), q, os.pin_direction(opin)));
                    }
                }
            }
            // Pins of this symbol in between block the line too.
            let own_block = (0..sym.pins.len() as u16).filter(|&o| o != pin).any(|o| {
                sym.pin_position(o).is_some_and(|q| {
                    let d = q - p;
                    (d.x * v.x + d.y * v.y) > EPS && (d.x * v.y - d.y * v.x).abs() < EPS
                })
            });
            if own_block {
                continue;
            }
            ahead.sort_by(|a, b| a.0.total_cmp(&b.0));
            let Some(&(len, to, q, to_dir)) = ahead.first() else {
                continue;
            };
            let facing = to_dir.is_some_and(|d| {
                let w = d.vector();
                (w.x + v.x).abs() < EPS && (w.y + v.y).abs() < EPS
            });
            let partner = to.as_pin().map(|r| r.symbol);
            let through_body = |s: SymbolId| {
                Some(s) != partner
                    && project
                        .symbol(s)
                        .and_then(outline)
                        .is_some_and(|lines| lines.iter().any(|&(c, d)| segments_touch(p, q, c, d)))
            };
            if facing
                && is_free(project, to)
                && !is_declined(project, sym, pin, to)
                && !crosses_wire(project, page, p, len, v)
                && !others.iter().any(|&s| through_body(s))
            {
                let wire = FacingWire {
                    from,
                    to,
                    a: p,
                    b: q,
                };
                let verdict = match to
                    .as_pin()
                    .and_then(|r| Some((r.pin, project.symbol(r.symbol)?)))
                {
                    Some((opin, os)) => judge(sym, pin, os, opin),
                    None => crate::pinkind::Verdict::Wire,
                };
                match verdict {
                    crate::pinkind::Verdict::Wire => out.wires.push(wire),
                    crate::pinkind::Verdict::Ask(reason) => out.held.push(HeldWire {
                        wire,
                        reason,
                        possible: true,
                    }),
                    crate::pinkind::Verdict::Refuse(reason) => out.held.push(HeldWire {
                        wire,
                        reason,
                        possible: false,
                    }),
                }
            }
        }
    }
    out
}

/// Kind of [`novo_core::Dismissal`] that remembers a declined facing-pin
/// proposal, so it does not return (DESIGN.md §2). The pins follow the
/// sorted subjects: `connect.facing:3-1` declines pin 3 of the first
/// symbol to pin 1 of the second.
pub const FACING_PROPOSAL: &str = "connect.facing";

/// The dismissal kind and subjects for a facing proposal between two pins.
fn facing_dismissal(a: PinRef, b: PinRef) -> (String, Vec<AnyId>) {
    let (first, second) = if (a.symbol, a.pin) <= (b.symbol, b.pin) {
        (a, b)
    } else {
        (b, a)
    };
    (
        format!("{FACING_PROPOSAL}:{}-{}", first.pin, second.pin),
        vec![first.symbol.into(), second.symbol.into()],
    )
}

/// Whether the proposal from pin `pin` of `sym` to `to` was declined.
fn is_declined(project: &Project, sym: &SymbolInstance, pin: u16, to: Endpoint) -> bool {
    to.as_pin().is_some_and(|r| {
        let (proposal, subjects) = facing_dismissal(
            PinRef {
                symbol: sym.id,
                pin,
            },
            r,
        );
        project.is_dismissed(&proposal, &subjects)
    })
}

/// Declines a proposed facing wire for good (undoable): it is not proposed
/// again for these two pins, until either symbol is deleted.
pub fn decline(tx: &mut Tx<'_>, proposal: &FacingWire) -> Result<()> {
    if let (Some(a), Some(b)) = (proposal.from.as_pin(), proposal.to.as_pin()) {
        let (kind, subjects) = facing_dismissal(a, b);
        tx.dismiss(kind, subjects)?;
    }
    Ok(())
}

/// Whether segment `ab` meets segment `cd`, touching included.
pub(super) fn segments_touch(a: Point, b: Point, c: Point, d: Point) -> bool {
    let cross =
        |o: Point, p: Point, q: Point| (p.x - o.x) * (q.y - o.y) - (p.y - o.y) * (q.x - o.x);
    let on = |p: Point, q: Point, r: Point| {
        r.x >= p.x.min(q.x) - EPS
            && r.x <= p.x.max(q.x) + EPS
            && r.y >= p.y.min(q.y) - EPS
            && r.y <= p.y.max(q.y) + EPS
    };
    let (d1, d2, d3, d4) = (
        cross(c, d, a),
        cross(c, d, b),
        cross(a, b, c),
        cross(a, b, d),
    );
    if ((d1 > EPS && d2 < -EPS) || (d1 < -EPS && d2 > EPS))
        && ((d3 > EPS && d4 < -EPS) || (d3 < -EPS && d4 > EPS))
    {
        return true;
    }
    (d1.abs() <= EPS && on(c, d, a))
        || (d2.abs() <= EPS && on(c, d, b))
        || (d3.abs() <= EPS && on(a, b, c))
        || (d4.abs() <= EPS && on(a, b, d))
}

/// Whether a straight line from `p` along `v` for `len` would cross or run
/// over an existing wire.
fn crosses_wire(project: &Project, page: PageId, p: Point, len: f64, v: Point) -> bool {
    let end = Point::new(p.x + v.x * len, p.y + v.y * len);
    let mid = Point::new((p.x + end.x) / 2.0, (p.y + end.y) / 2.0);
    // A wire running along the line covers its middle; a crossing wire
    // passes through some point of it.
    if !wires_through(project, page, mid).is_empty() {
        return true;
    }
    project.page_contents(page).wires.into_iter().any(|w| {
        let Some(pts) = wire_points(project, w) else {
            return false;
        };
        pts.windows(2).any(|s| segments_cross(p, end, s[0], s[1]))
    })
}

/// Whether two axis-aligned segments cross in their interiors.
fn segments_cross(a: Point, b: Point, c: Point, d: Point) -> bool {
    let vertical = |u: Point, w: Point| (u.x - w.x).abs() < EPS;
    let (v, h) = match (vertical(a, b), vertical(c, d)) {
        (true, false) => ((a, b), (c, d)),
        (false, true) => ((c, d), (a, b)),
        _ => return false,
    };
    let x = v.0.x;
    let y = h.0.y;
    let within = |t: f64, u: f64, w: f64| t > u.min(w) + EPS && t < u.max(w) - EPS;
    within(x, h.0.x, h.1.x) && within(y, v.0.y, v.1.y)
}
