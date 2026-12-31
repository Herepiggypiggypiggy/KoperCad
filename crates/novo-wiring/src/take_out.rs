//! Taking a part out of a circuit and joining what was wired to it: the spare contact between two
//! others goes, and the wire runs straight on.
//!
//! Only the points a current passes between are joined: the two sides of a contact, a fuse, a
//! breaker pole or a terminal. A coil or a lamp uses the current, so joining its wires would be a
//! short circuit; it is refused.

use std::collections::BTreeSet;

use novo_core::{Endpoint, ModelError, Project, Result, SymbolId, Tx, Wire, WireId};

use crate::edit::{delete, tidy_junctions};
use crate::suppress::reached;

/// The pairs of connection points of `symbol` whose wires can be joined: a current passes from one
/// to the other, and both have a wire. A changeover joins the side that is wired.
pub fn pairs(project: &Project, symbol: SymbolId) -> Vec<(u16, u16)> {
    let Some(s) = project.symbol(symbol) else {
        return Vec::new();
    };
    let wired = |pin: u16| {
        project
            .wires_at(Endpoint::pin(symbol, pin))
            .next()
            .is_some()
    };
    let mut used: BTreeSet<u16> = BTreeSet::new();
    let mut out = Vec::new();
    for group in s.pass_through.iter().chain(&s.bridges) {
        let ends: Vec<u16> = group.iter().copied().filter(|p| wired(*p)).collect();
        if let [a, b] = ends[..]
            && !used.contains(&a)
            && !used.contains(&b)
        {
            used.extend([a, b]);
            out.push((a, b));
        }
    }
    out
}

/// Takes `symbols` out and joins the wires on both sides of each; how many wires were joined.
/// Refused when one of them has no two wires to join.
pub fn take_out(tx: &mut Tx<'_>, symbols: &[SymbolId]) -> Result<usize> {
    let mut joined = 0;
    for &symbol in symbols {
        // Taking out the one before may have changed what is wired here.
        let pairs = pairs(tx.project(), symbol);
        if pairs.is_empty() {
            return Err(ModelError::Refused {
                what: "Take out".into(),
                reason: "nothing passes through it from one wire to another".into(),
            });
        }
        // Both sides joined by another way too: the part stands in parallel, and a wire in its
        // place would bridge what is beside it.
        joined += pairs.len();
        let mut dots = Vec::new();
        for &(a, b) in &pairs {
            for pin in [a, b] {
                let end = Endpoint::pin(symbol, pin);
                let project = tx.project();
                let s = project
                    .symbol(symbol)
                    .ok_or(ModelError::NotFound(symbol.into()))?;
                let (page, at) = (s.page, s.pin_position(pin));
                let at = at.ok_or(ModelError::NotFound(symbol.into()))?;
                let wires: Vec<WireId> = project.wires_at(end).collect();
                let dot = tx.add_junction(page, at)?;
                for w in wires {
                    tx.update::<Wire>(w, |w| {
                        for e in [&mut w.from, &mut w.to] {
                            if *e == end {
                                *e = Endpoint::junction(dot);
                            }
                        }
                    })?;
                }
                dots.push(dot);
            }
        }
        delete(tx, &[symbol.into()])?;
        // With the part gone and nothing in its place yet: sides that still reach each other
        // had it in parallel. The refusal takes all of this back.
        let nets = tx.project().netlist();
        for &pair in dots.as_chunks::<2>().0 {
            let [from, to] = pair.map(Endpoint::junction);
            if let Some(other) = nets.net_of(to)
                && reached(tx.project(), from, &|_| false).contains(&other)
            {
                return Err(ModelError::Refused {
                    what: "Take out".into(),
                    reason: "it stands in parallel with other parts, a wire in its place would \
bridge them: delete it instead"
                        .into(),
                });
            }
        }
        for &pair in dots.as_chunks::<2>().0 {
            tx.connect(Endpoint::junction(pair[0]), Endpoint::junction(pair[1]))?;
        }
        // A dot with two wires is one wire; where more came together the dot stays.
        tidy_junctions(tx, &dots)?;
    }
    Ok(joined)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;
    use crate::edit::{PlaceOptions, place};
    use novo_core::{Document, Placement, Point};

    /// Two contacts above a coil, wired from the top down.
    fn drawn() -> (Document, [SymbolId; 3]) {
        let c = Catalog::builtin();
        let mut doc = Document::new(Project::new("P"));
        let (ids, _) = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                let mut put = |key: &str, y: f64| {
                    let at = Placement::at(Point::new(60.0, y));
                    place(tx, page, c.get(key).unwrap(), at, &PlaceOptions::default())
                };
                let ids = [
                    put("iec/contacts/no", 40.0)?,
                    put("iec/contacts/no", 80.0)?,
                    put("iec/coils/relay", 120.0)?,
                ];
                for pair in ids.windows(2) {
                    let pin = |s, low: bool| {
                        let sym = tx.project().symbol(s).unwrap();
                        let y = |i: &u16| sym.pin_position(*i).unwrap().y;
                        let pins = 0..sym.pins.len() as u16;
                        let by = |a: &u16, b: &u16| y(a).total_cmp(&y(b));
                        let pin = if low {
                            pins.max_by(by)
                        } else {
                            pins.min_by(by)
                        };
                        Endpoint::pin(s, pin.unwrap())
                    };
                    let (from, to) = (pin(pair[0], true), pin(pair[1], false));
                    tx.connect(from, to)?;
                }
                Ok(ids)
            })
            .unwrap();
        (doc, ids)
    }

    #[test]
    fn the_wire_runs_on_where_the_contact_was() {
        let (mut doc, [first, second, coil]) = drawn();
        let (joined, _) = doc
            .transact("take out", |tx| take_out(tx, &[second]))
            .unwrap();
        assert_eq!(joined, 1);
        let p = doc.project();
        assert!(p.symbol(second).is_none());
        let wires: Vec<&Wire> = p.wires().collect();
        assert_eq!(wires.len(), 1);
        let ends = wires[0].ends().map(|e| match e {
            Endpoint::Pin { symbol, .. } => symbol,
            _ => panic!("an open end"),
        });
        assert!(ends.contains(&first) && ends.contains(&coil));
        assert!(wires[0].route.is_empty(), "straight on");
        assert_eq!(p.junctions().count(), 0);
        doc.undo().unwrap();
        assert_eq!(doc.project().wires().count(), 2);
    }

    #[test]
    fn a_coil_is_refused_and_so_is_a_part_with_one_wire() {
        let (mut doc, [first, _, coil]) = drawn();
        for symbol in [first, coil] {
            assert!(pairs(doc.project(), symbol).is_empty());
            let done = doc.transact("take out", |tx| take_out(tx, &[symbol]));
            assert!(done.is_err());
        }
        assert_eq!(doc.project().wires().count(), 2);
    }

    #[test]
    fn a_seal_in_contact_is_not_replaced_by_a_wire() {
        use crate::text_circuit::{draw_all, parse};
        let c = Catalog::builtin();
        let mut doc = Document::new(Project::new("P"));
        let page = doc.transact("page", |tx| tx.add_page("1")).unwrap().0;
        let pieces = parse(
            doc.project(),
            &c,
            "L1, S1 pushbutton_no, K1 contactor coil, N",
        );
        let line = vec![pieces.into_iter().map(|p| p.1.unwrap()).collect()];
        let drawn = doc
            .transact("text", |tx| draw_all(tx, &c, page, &line))
            .unwrap()
            .0;
        let button = *drawn
            .iter()
            .find(|&&s| {
                doc.project()
                    .symbol(s)
                    .is_some_and(|s| s.symbol.0.contains("pushbutton"))
            })
            .unwrap();
        let tag = novo_core::DeviceTag::parse("-K1").unwrap();
        let seal = doc
            .transact("seal", |tx| {
                crate::parallel::add(tx, &c, &[button], "iec/contacts/no", &tag)
            })
            .unwrap()
            .0;
        let e = doc.transact("out", |tx| take_out(tx, &[seal])).unwrap_err();
        assert!(e.to_string().contains("parallel"), "{e}");
    }

    #[test]
    fn a_seal_in_from_its_own_supply_symbol_is_not_replaced_by_a_wire() {
        use crate::text_circuit::{draw_all, parse};
        let c = Catalog::builtin();
        let mut doc = Document::new(Project::new("P"));
        let page = doc.transact("page", |tx| tx.add_page("1")).unwrap().0;
        let lines: Vec<Vec<_>> = [
            "+24V, S1 pushbutton_no, K1 contactor coil, 0V",
            "+24V, K1 no, 0V",
        ]
        .iter()
        .map(|l| parse(doc.project(), &c, l))
        .map(|l| l.into_iter().map(|p| p.1.unwrap()).collect())
        .collect();
        let drawn = doc
            .transact("text", |tx| draw_all(tx, &c, page, &lines))
            .unwrap()
            .0;
        let p = doc.project();
        let find = |key: &str| {
            *drawn
                .iter()
                .find(|&&s| p.symbol(s).is_some_and(|s| s.symbol.0.contains(key)))
                .unwrap()
        };
        let [contact, coil] = [find("contacts/no"), find("coils/")];
        // Its second point goes to A1 instead of the 0 V under it.
        let below: Vec<WireId> = p.wires_at(Endpoint::pin(contact, 1)).collect();
        let a1 = Endpoint::pin(coil, 0);
        doc.transact("seal", |tx| {
            for w in below {
                tx.remove(w)?;
            }
            tx.connect(Endpoint::pin(contact, 1), a1)
        })
        .unwrap();
        let e = doc
            .transact("out", |tx| take_out(tx, &[contact]))
            .unwrap_err();
        assert!(e.to_string().contains("parallel"), "{e}");
    }

    #[test]
    fn a_contact_bridged_over_a_jumper_is_in_parallel() {
        let (mut doc, [first, second, _]) = drawn();
        // A wire round the second contact's lower side back to its upper one, over two interruption
        // points of one name.
        let c = Catalog::builtin();
        doc.transact("bridge", |tx| {
            let page = tx.project().symbol(second).unwrap().page;
            let above = tx.project().wires_at(Endpoint::pin(first, 1)).next();
            let ends = tx.project().wire(above.unwrap()).unwrap().ends();
            let upper = ends[1];
            let below = tx.project().wires_at(Endpoint::pin(second, 1)).next();
            let lower = tx.project().wire(below.unwrap()).unwrap().ends()[0];
            for (i, end) in [upper, lower].into_iter().enumerate() {
                let at = Placement::at(Point::new(100.0, 40.0 + 40.0 * i as f64));
                let symbol = c.get("iec/connectivity/interruption_point").unwrap();
                let options = PlaceOptions::default();
                let mark = place(tx, page, symbol, at, &options)?;
                tx.update::<novo_core::SymbolInstance>(mark, |s| {
                    s.role = novo_core::SymbolRole::Interruption { name: "X".into() };
                })?;
                tx.connect(Endpoint::pin(mark, 0), end)?;
            }
            Ok(())
        })
        .unwrap();
        let e = doc
            .transact("out", |tx| take_out(tx, &[second]))
            .unwrap_err();
        assert!(e.to_string().contains("parallel"), "{e}");
    }
}
