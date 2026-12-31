//! A part across a coil: a varistor, a freewheeling diode or a signal lamp in parallel with each
//! selected coil, one of its own for every coil. The parts across the coils keep the switching
//! surges off the contacts and the electronics in the same cabinet.

use novo_core::{
    Endpoint, NetId, PotentialKind, Project, Result, SymbolId, SymbolInstance, SymbolRole, Tx,
};

use crate::catalog::Catalog;
use crate::parallel::{self, Part, refused};

/// What can stand across a coil: the name in the window, the symbol, and what it is for.
pub const PARTS: [(&str, &str, &str); 3] = [
    (
        "Varistor",
        "iec/passive/varistor",
        "Limits the surge when the coil switches off, on AC and on DC",
    ),
    (
        "Diode",
        "iec/passive/diode",
        "For DC coils only: no surge, but the coil drops out later",
    ),
    (
        "Lamp",
        "iec/signalling/lamp",
        "Shows that the coil has voltage",
    ),
];
const DIODE: &str = "iec/passive/diode";

/// The coils among `symbols`.
pub fn coils(project: &Project, catalog: &Catalog, symbols: &[SymbolId]) -> Vec<SymbolId> {
    let coil = |id: &SymbolId| {
        project.symbol(*id).is_some_and(|s| {
            matches!(s.role, SymbolRole::Device { .. })
                && s.pins.len() == 2
                && catalog
                    .get(&s.symbol.0)
                    .is_some_and(|c| c.id.contains("/coils/"))
        })
    };
    symbols.iter().copied().filter(coil).collect()
}

/// The kinds of potential that the net at `start` leads to, through contacts, fuses, terminals and
/// whatever else passes current on, but not through a coil or a lamp. `skip` leaves symbols out.
pub(crate) fn supplies(
    project: &Project,
    start: Endpoint,
    skip: &dyn Fn(&SymbolInstance) -> bool,
) -> Vec<PotentialKind> {
    let nets = project.netlist();
    reached(project, start, skip)
        .into_iter()
        .flat_map(|net| nets.net(net).defined.iter())
        .filter_map(|id| Some(project.potential(*id)?.kind))
        .collect()
}

/// Coils, lamps and what stands across them pass nothing on.
pub(crate) fn is_load(s: &SymbolInstance) -> bool {
    s.symbol.0.contains("/coils/")
        || s.symbol.0.contains("/signalling/")
        || PARTS.iter().any(|p| p.1 == s.symbol.0)
}

/// The nets the net at `start` passes current on to, itself included.
pub(crate) fn reached(
    project: &Project,
    start: Endpoint,
    skip: &dyn Fn(&SymbolInstance) -> bool,
) -> Vec<NetId> {
    let nets = project.netlist();
    let mut seen: Vec<_> = nets.net_of(start).into_iter().collect();
    let mut next = 0;
    while let Some(&net) = seen.get(next) {
        next += 1;
        // The same supply drawn elsewhere is the same place.
        for &potential in &nets.net(net).defined {
            for other in nets.nets() {
                if other.defined.contains(&potential) && !seen.contains(&other.id) {
                    seen.push(other.id);
                }
            }
        }
        for s in project.symbols() {
            if is_load(s) || skip(s) {
                continue;
            }
            // What the symbol itself says passes: its switched poles and its bridges.
            for group in s.pass_through.iter().chain(&s.bridges) {
                let ends: Vec<NetId> = group
                    .iter()
                    .filter_map(|&pin| nets.net_of(Endpoint::pin(s.id, pin)))
                    .collect();
                if ends.contains(&net) {
                    for other in ends {
                        if !seen.contains(&other) {
                            seen.push(other);
                        }
                    }
                }
            }
        }
    }
    seen
}

/// Whether another device with this symbol is across the coil already.
fn has(project: &Project, coil: SymbolId, key: &str) -> bool {
    let nets = project.netlist();
    let sides = |s: SymbolId| [0, 1].map(|i| nets.net_of(Endpoint::pin(s, i)));
    let [Some(a), Some(b)] = sides(coil) else {
        return false;
    };
    project.symbols().any(|s| {
        s.id != coil && s.symbol.0 == key && s.pins.len() == 2 && {
            let ends = sides(s.id);
            ends == [Some(a), Some(b)] || ends == [Some(b), Some(a)]
        }
    })
}

/// Which pin of the coil the cathode of a diode goes to: the one on the plus side. Refused when
/// either side leads to a line or a neutral, where the diode would be a short circuit, and when the
/// drawing does not say which side is plus.
fn plus_pin(project: &Project, coil: SymbolId) -> Result<u16> {
    let sides = [0, 1].map(|i| supplies(project, Endpoint::pin(coil, i), &|_| false));
    let any = |i: usize, kind: PotentialKind| sides[i].contains(&kind);
    if (0..2).any(|i| any(i, PotentialKind::Line) || any(i, PotentialKind::Neutral)) {
        return Err(refused(
            "a diode across a coil on AC is a short circuit; take a varistor",
        ));
    }
    let [plus, minus] = [PotentialKind::DcPositive, PotentialKind::DcNegative];
    let first = (any(0, plus) || any(1, minus)) && !(any(0, minus) || any(1, plus));
    let second = (any(1, plus) || any(0, minus)) && !(any(1, minus) || any(0, plus));
    if first == second {
        return Err(refused(
            "the drawing does not say which side of the coil is plus: draw its supplies first",
        ));
    }
    Ok(u16::from(second))
}

/// Draws the part `key` across every one of `coils`; how many. A coil that has one gets none.
pub fn across_each(
    tx: &mut Tx<'_>,
    catalog: &Catalog,
    coils: &[SymbolId],
    key: &str,
) -> Result<usize> {
    let mut drawn = 0;
    for &coil in coils {
        if has(tx.project(), coil, key) {
            continue;
        }
        let first = match key == DIODE {
            // The cathode is the second pin of the symbol.
            true => Some(Endpoint::pin(coil, 1 - plus_pin(tx.project(), coil)?)),
            false => None,
        };
        let part = Part {
            key,
            parent: None,
            first,
        };
        parallel::add_part(tx, catalog, &[coil], &part)?;
        drawn += 1;
    }
    Ok(drawn)
}

#[cfg(test)]
mod tests {
    use novo_core::{Document, Placement, Point, Potential};

    use super::*;
    use crate::edit::{PlaceOptions, place};
    use crate::potential::PotentialSpec;
    use crate::supply::feed_each;

    const VARISTOR: &str = "iec/passive/varistor";

    /// The potentials of the net at a pin.
    fn at_pin(project: &Project, end: Endpoint) -> Vec<Potential> {
        let nets = project.netlist();
        let Some(net) = nets.net_of(end) else {
            return Vec::new();
        };
        let defined = nets.net(net).defined.iter();
        defined
            .filter_map(|id| project.potential(*id).cloned())
            .collect()
    }

    /// Two relay coils with `plus` at A1 and `minus` at A2.
    fn drawn(plus: PotentialSpec, minus: PotentialSpec) -> (Document, Vec<SymbolId>) {
        let c = &Catalog::builtin();
        let mut doc = Document::new(Project::new("P"));
        let coils = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                let mut ids = Vec::new();
                for x in [80.0, 140.0] {
                    let coil = c.get("iec/coils/relay").unwrap();
                    let at = Placement::at(Point::new(x, 120.0));
                    ids.push(place(tx, page, coil, at, &PlaceOptions::default())?);
                }
                for (pin, spec) in [(0, &plus), (1, &minus)] {
                    let ends: Vec<Endpoint> = ids.iter().map(|s| Endpoint::pin(*s, pin)).collect();
                    feed_each(tx, c, &ends, spec)?;
                }
                Ok(ids)
            })
            .unwrap()
            .0;
        (doc, coils)
    }

    fn dc() -> [PotentialSpec; 2] {
        [
            PotentialSpec::new("+24 V", PotentialKind::DcPositive, Some(24.0)),
            PotentialSpec::new("0 V", PotentialKind::DcNegative, Some(0.0)),
        ]
    }

    /// The net names at the two pins of the drawn parts with this symbol.
    fn sides(doc: &Document, key: &str) -> Vec<[String; 2]> {
        let p = doc.project();
        let name = |s, i| {
            let found = at_pin(p, Endpoint::pin(s, i));
            found.first().map(|p| p.name.clone()).unwrap_or_default()
        };
        p.symbols()
            .filter(|s| s.symbol.0 == key)
            .map(|s| [name(s.id, 0), name(s.id, 1)])
            .collect()
    }

    #[test]
    fn every_coil_gets_its_own_varistor_and_a_second_time_none() {
        let c = &Catalog::builtin();
        let [plus, minus] = dc();
        let (mut doc, ids) = drawn(plus, minus);
        assert_eq!(coils(doc.project(), c, &ids), ids);
        let mut run = || {
            doc.transact("across", |tx| across_each(tx, c, &ids, VARISTOR))
                .unwrap()
                .0
        };
        assert_eq!((run(), run()), (2, 0));
        assert_eq!(
            sides(&doc, VARISTOR),
            [["+24 V", "0 V"], ["+24 V", "0 V"]].map(|s| s.map(String::from))
        );
        let p = doc.project();
        let of = |s: &novo_core::SymbolInstance| s.device();
        let mut devices: Vec<_> = p.symbols().filter_map(of).collect();
        devices.dedup();
        assert_eq!(devices.len(), 4, "each varistor is a device of its own");
    }

    #[test]
    fn the_cathode_of_a_diode_goes_to_plus_whichever_pin_that_is() {
        let c = &Catalog::builtin();
        for swapped in [false, true] {
            let [plus, minus] = dc();
            let (mut doc, ids) = match swapped {
                false => drawn(plus, minus),
                true => drawn(minus, plus),
            };
            doc.transact("across", |tx| across_each(tx, c, &ids, DIODE))
                .unwrap();
            for [anode, cathode] in sides(&doc, DIODE) {
                assert_eq!((anode.as_str(), cathode.as_str()), ("0 V", "+24 V"));
            }
        }
    }

    #[test]
    fn a_diode_on_ac_is_refused_and_leaves_nothing() {
        let c = &Catalog::builtin();
        let (mut doc, ids) = drawn(
            PotentialSpec::new("L1", PotentialKind::Line, Some(230.0)),
            PotentialSpec::new("N", PotentialKind::Neutral, Some(0.0)),
        );
        let before = doc.project().symbols().count();
        let e = doc
            .transact("across", |tx| across_each(tx, c, &ids, DIODE))
            .unwrap_err();
        assert!(e.to_string().contains("short circuit"), "{e}");
        assert_eq!(doc.project().symbols().count(), before);
        doc.transact("across", |tx| across_each(tx, c, &ids, VARISTOR))
            .unwrap();
    }

    /// The overload contact between A2 and the supply: the supplies are still found.
    #[test]
    fn a_contact_between_the_coil_and_its_supply_changes_nothing() {
        use crate::text_circuit::{draw_all, parse};
        let c = &Catalog::builtin();
        let coil_of = |line: &str| {
            let mut doc = Document::new(Project::new("P"));
            let page = doc.transact("page", |tx| tx.add_page("1")).unwrap().0;
            let pieces = parse(doc.project(), c, line);
            let circuit = vec![pieces.into_iter().map(|p| p.1.unwrap()).collect()];
            let new = doc
                .transact("text", |tx| draw_all(tx, c, page, &circuit))
                .unwrap()
                .0;
            let coil = coils(doc.project(), c, &new)[0];
            doc.transact("diode", |tx| across_each(tx, c, &[coil], DIODE))
                .map(|_| plus_pin(doc.project(), coil).unwrap())
        };
        let ac = coil_of("L1, S1 pushbutton_no, K1 contactor coil, F1 nc, N");
        assert!(ac.unwrap_err().to_string().contains("AC"));
        assert_eq!(
            coil_of("0V, S1 pushbutton_no, K1 contactor coil, F1 nc, +24V").unwrap(),
            1
        );
        assert_eq!(
            coil_of("+24V, S1 pushbutton_no, K1 contactor coil, F1 nc, 0V").unwrap(),
            0
        );
    }
}
