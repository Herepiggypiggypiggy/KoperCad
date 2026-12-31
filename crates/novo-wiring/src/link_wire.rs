//! A long wire as two links, and back.
//!
//! [`cut`] takes the middle out of a wire: each end keeps a short piece with an interruption
//! point, and the two points have the same name, so the connection stays what it was. [`join`]
//! draws one wire again where two such points on a page name each other.

use novo_core::{
    AnyId, Endpoint, ModelError, Project, Result, SymbolId, SymbolRole, Tx, Wire, WireId,
};

use crate::catalog::Catalog;
use crate::relocate::{cut_end, owner, stub};

fn refused(what: &str, reason: impl Into<String>) -> ModelError {
    ModelError::Refused {
        what: what.into(),
        reason: reason.into(),
    }
}

/// The cable `wire` is a core of.
pub(crate) fn cable_of(project: &Project, wire: WireId) -> Option<String> {
    project.referrers(wire).find_map(|r| match r {
        AnyId::Cable(c) => project.cable(c).map(|c| c.tag.to_string()),
        _ => None,
    })
}

const CUT: &str = "Cut into two links";
const JOIN: &str = "Join into one wire";

/// Cuts every wire of `wires`; the names of the new pairs with their points.
pub fn cut(
    tx: &mut Tx<'_>,
    catalog: &Catalog,
    wires: &[WireId],
) -> Result<Vec<(String, [SymbolId; 2])>> {
    let mut done = Vec::new();
    for &id in wires {
        let project = tx.project();
        let Some(wire) = project.wire(id).cloned() else {
            continue;
        };
        if let Some(cable) = cable_of(project, id) {
            return Err(refused(
                CUT,
                format!("the wire is a core of cable {cable}. Take the core off first"),
            ));
        }
        let points = crate::geometry::wire_points(project, id).unwrap_or_default();
        let length: f64 = points
            .windows(2)
            .map(|p| (p[1].x - p[0].x).hypot(p[1].y - p[0].y))
            .sum();
        // Two points with their names and a piece of wire each: shorter than that they would lie
        // over each other.
        if length < SHORTEST {
            return Err(refused(
                CUT,
                format!("the wire is {length:.0} mm long, it takes {SHORTEST:.0} mm for two links"),
            ));
        }
        let first = owner(wire.from);
        let same = first == owner(wire.to);
        let (Some((_, here)), Some((_, there))) = (
            // A wire from a symbol to itself has the same owner at both ends.
            cut_end(project, &wire, |o| Some(o) == first),
            cut_end(project, &wire, |o| Some(o) != first),
        ) else {
            continue;
        };
        if same {
            return Err(refused(CUT, "both ends of the wire are on one symbol"));
        }
        let name = crate::edit::free_interruption_name(project);
        tx.remove(id)?;
        let pair = [(wire.from, here), (wire.to, there)].map(|(end, towards)| {
            stub(tx, catalog, wire.page, end, towards, &name, &wire).map_err(|e| match e {
                ModelError::Refused { reason, .. } => refused(CUT, reason),
                other => other,
            })
        });
        let [a, b] = pair;
        done.push((name, [a?, b?]));
    }
    Ok(done)
}

/// The least length of a wire that is cut, in mm.
pub const SHORTEST: f64 = 40.0;

/// The wires at an interruption point.
fn wires_at(project: &Project, point: SymbolId) -> Vec<WireId> {
    project
        .wires()
        .filter(|w| owner(w.from) == Some(point.into()) || owner(w.to) == Some(point.into()))
        .map(|w| w.id)
        .collect()
}

/// Draws one wire for every pair of interruption points that `points` name; the new wires.
pub fn join(tx: &mut Tx<'_>, points: &[SymbolId]) -> Result<Vec<WireId>> {
    let mut names: Vec<String> = Vec::new();
    for &id in points {
        if let Some(SymbolRole::Interruption { name }) = tx.project().symbol(id).map(|s| &s.role)
            && !names.contains(name)
        {
            names.push(name.clone());
        }
    }
    let mut done = Vec::new();
    for name in names {
        let project = tx.project();
        let called: Vec<_> = project
            .symbols()
            .filter(|s| matches!(&s.role, SymbolRole::Interruption { name: n } if *n == name))
            .map(|s| (s.id, s.page))
            .collect();
        let [(a, on), (b, other)] = called.as_slice() else {
            let n = called.len();
            return Err(refused(
                JOIN,
                format!("{n} interruption points are called {name}, it takes two"),
            ));
        };
        if on != other {
            let page = |id| project.page(id).map_or("", |p| p.name.as_str());
            return Err(refused(
                JOIN,
                format!(
                    "the points {name} are on pages {} and {}",
                    page(*on),
                    page(*other)
                ),
            ));
        }
        let (at_a, at_b) = (wires_at(project, *a), wires_at(project, *b));
        let ([wa], [wb]) = (at_a.as_slice(), at_b.as_slice()) else {
            return Err(refused(
                JOIN,
                format!("each point {name} needs exactly one wire"),
            ));
        };
        if wa == wb {
            return Err(refused(
                JOIN,
                format!("the points {name} are wired to each other"),
            ));
        }
        if let Some(cable) = cable_of(project, *wa).or_else(|| cable_of(project, *wb)) {
            return Err(refused(
                JOIN,
                format!("a wire at {name} is a core of cable {cable}. Take the core off first"),
            ));
        }
        let far = |wire: WireId, point: SymbolId| -> Option<(Endpoint, Wire)> {
            let w = project.wire(wire)?;
            let end = if owner(w.from) == Some(point.into()) {
                w.to
            } else {
                w.from
            };
            Some((end, w.clone()))
        };
        let (Some((from, first)), Some((to, second))) = (far(*wa, *a), far(*wb, *b)) else {
            continue;
        };
        let (page, a, b) = (*on, *a, *b);
        tx.remove(first.id)?;
        tx.remove(second.id)?;
        tx.remove(a)?;
        tx.remove(b)?;
        let wire = tx.connect_on(page, from, to)?;
        tx.update::<Wire>(wire, |w| {
            w.number = first.number.clone().or(second.number.clone());
            w.color = first.color.clone().or(second.color.clone());
            w.cross_section_mm2 = first.cross_section_mm2.or(second.cross_section_mm2);
            w.potential = first.potential.or(second.potential);
            w.properties = second.properties.clone();
            w.properties.extend(first.properties.clone());
        })?;
        crate::edit::reroute(tx, wire)?;
        done.push(wire);
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::{PlaceOptions, draw_wire, place};
    use crate::geometry::Target;
    use novo_core::{Document, PageId, Placement, Point};

    /// A contact and a coil `gap` mm below it, wired, with wire number 7.
    fn rung(gap: f64) -> (Document, Catalog, PageId, WireId, [Endpoint; 2]) {
        let mut doc = Document::new(Project::new("T"));
        let c = Catalog::builtin();
        let ((page, wire, ends), _) = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                let mut put = |id: &str, y: f64| {
                    let symbol = c.get(id).unwrap().clone();
                    let at = Placement::at(Point::new(60.0, y));
                    place(tx, page, &symbol, at, &PlaceOptions::default())
                };
                let a = put("iec/contacts/no", 60.0)?;
                let b = put("iec/coils/relay", 60.0 + gap)?;
                let ends = [Endpoint::pin(a, 1), Endpoint::pin(b, 0)];
                let [from, to] =
                    ends.map(|e| Target::Endpoint(e, tx.project().endpoint_position(e).unwrap()));
                let wire = draw_wire(tx, page, from, &[], to)?;
                tx.update::<Wire>(wire, |w| w.number = Some("7".into()))?;
                Ok((page, wire, ends))
            })
            .unwrap();
        (doc, c, page, wire, ends)
    }

    fn one_net(doc: &Document, [a, b]: [Endpoint; 2]) -> bool {
        let nets = doc.project().netlist();
        nets.net_of(a).is_some() && nets.net_of(a) == nets.net_of(b)
    }

    #[test]
    fn a_cut_wire_stays_one_connection_and_can_be_joined_again() {
        let (mut doc, c, page, wire, ends) = rung(100.0);
        let (pairs, _) = doc.transact("cut", |tx| cut(tx, &c, &[wire])).unwrap();
        let [(name, points)] = pairs.as_slice() else {
            panic!("{pairs:?}");
        };
        let p = doc.project();
        assert!(!name.is_empty());
        assert_eq!(p.page_contents(page).wires.len(), 2);
        assert!(p.wires().all(|w| w.number.as_deref() == Some("7")));
        assert!(one_net(&doc, ends));
        let (wires, _) = doc.transact("join", |tx| join(tx, &points[..1])).unwrap();
        let p = doc.project();
        assert_eq!(p.wires().map(|w| w.id).collect::<Vec<_>>(), wires);
        assert_eq!(p.symbols().count(), 2);
        assert_eq!(p.wire(wires[0]).unwrap().number.as_deref(), Some("7"));
        assert!(one_net(&doc, ends));
    }

    #[test]
    fn what_cannot_be_done_is_refused_with_the_reason_and_changes_nothing() {
        let (mut doc, c, _, wire, _) = rung(40.0);
        let before = doc.project().clone();
        let why = doc
            .transact("cut", |tx| cut(tx, &c, &[wire]))
            .unwrap_err()
            .to_string();
        assert!(why.contains("mm long"), "{why}");
        assert_eq!(doc.project().wires().count(), before.wires().count());

        let (mut doc, c, _, wire, _) = rung(100.0);
        let (pairs, _) = doc.transact("cut", |tx| cut(tx, &c, &[wire])).unwrap();
        let [a, b] = pairs[0].1;
        doc.transact("drop one", |tx| crate::edit::delete(tx, &[b.into()]))
            .unwrap();
        let why = doc
            .transact("join", |tx| join(tx, &[a]))
            .unwrap_err()
            .to_string();
        assert!(why.contains("it takes two"), "{why}");
    }
}
