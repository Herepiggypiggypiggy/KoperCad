//! Two coils that lock each other out: in the line of each comes a break contact of the other, the
//! way a reversing starter keeps its two directions apart.

use novo_core::{
    DeviceTag, Endpoint, ModelError, Project, Result, SymbolId, SymbolInstance, Tx, WireId,
};

use crate::catalog::Catalog;
use crate::series;
use crate::suppress::{self, supplies};

/// The break contact that is drawn.
const BREAK: &str = "iec/contacts/nc";

fn refused(reason: impl Into<String>) -> ModelError {
    ModelError::Refused {
        what: "Interlock".into(),
        reason: reason.into(),
    }
}

/// The two coils among the selected symbols, when there are just two and of different devices.
pub fn pair(project: &Project, catalog: &Catalog, symbols: &[SymbolId]) -> Option<[SymbolId; 2]> {
    let coils = suppress::coils(project, catalog, symbols);
    let pair = <[SymbolId; 2]>::try_from(coils).ok()?;
    let device = |s: SymbolId| project.symbol(s).and_then(|s| s.device());
    (device(pair[0]) != device(pair[1])).then_some(pair)
}

fn tag_of(project: &Project, symbol: SymbolId) -> Result<DeviceTag> {
    let device = project.symbol(symbol).and_then(|s| s.device());
    let device = device.and_then(|d| project.device(d));
    device
        .map(|d| d.tag.clone())
        .ok_or_else(|| refused("a coil is gone"))
}

/// Whether the side at `end` leads to something that can feed it: a supply, or an output of a PLC
/// or a safety relay.
fn fed(project: &Project, end: Endpoint, skip: &dyn Fn(&SymbolInstance) -> bool) -> bool {
    if !supplies(project, end, skip).is_empty() {
        return true;
    }
    let nets = project.netlist();
    let near = suppress::reached(project, end, skip);
    project
        .symbols()
        .filter(|s| s.symbol.0.contains("/plc/") || s.symbol.0.ends_with("/safety/relay"))
        .any(|s| {
            (0..s.pins.len()).any(|pin| {
                nets.net_of(Endpoint::pin(s.id, pin as u16))
                    .is_some_and(|net| near.contains(&net))
            })
        })
}

/// Whether a break contact of the device of `other` is in series with `coil`: without it one side
/// of the coil no longer leads to any supply. One in another line, such as a lamp's, does not count.
fn locked(project: &Project, coil: SymbolId, other: SymbolId) -> bool {
    let device = project.symbol(other).and_then(|s| s.device());
    let contact = |s: &SymbolInstance| s.symbol.0 == BREAK && s.device() == device;
    (0..2).any(|pin| {
        let end = Endpoint::pin(coil, pin);
        fed(project, end, &|_| false) && !fed(project, end, &contact)
    })
}

/// The wire that ends on the first point of a coil (A1): the only one there.
fn feeding(project: &Project, coil: SymbolId) -> Result<WireId> {
    let tag = tag_of(project, coil)?;
    let wires: Vec<WireId> = project.wires_at(Endpoint::pin(coil, 0)).collect();
    match wires[..] {
        [wire] => Ok(wire),
        [] => Err(refused(format!("{tag} has no wire at A1 yet"))),
        _ => Err(refused(format!(
            "{tag} has more than one wire at A1: join them above it first"
        ))),
    }
}

/// Draws the missing break contacts of the pair; how many. One that is there already stays the
/// only one.
pub fn interlock(tx: &mut Tx<'_>, catalog: &Catalog, coils: [SymbolId; 2]) -> Result<usize> {
    let mut drawn = 0;
    for (coil, other) in [(coils[0], coils[1]), (coils[1], coils[0])] {
        if locked(tx.project(), coil, other) {
            continue;
        }
        let wire = feeding(tx.project(), coil)?;
        // Without both supplies drawn a contact in series cannot be told, and every press would
        // draw one more.
        let supplied = |pin| fed(tx.project(), Endpoint::pin(coil, pin), &|_| false);
        if !(supplied(0) && supplied(1)) {
            let tag = tag_of(tx.project(), coil)?;
            return Err(refused(format!("draw the supplies of {tag} first")));
        }
        let tag = tag_of(tx.project(), other)?;
        series::add(tx, catalog, wire, BREAK, &tag)?;
        drawn += 1;
    }
    Ok(drawn)
}

#[cfg(test)]
mod tests {
    use novo_core::{Document, PageId, Placement, Point};

    use crate::edit::{PlaceOptions, place};

    use super::*;
    use crate::text_circuit::{Piece, draw_all, parse};

    /// Two coils with a button each; `K1`'s line has a break contact of K2 with `half`.
    fn drawn(half: bool) -> (Document, [SymbolId; 2]) {
        let c = Catalog::builtin();
        let mut doc = Document::new(Project::new("P"));
        let page: PageId = doc.transact("page", |tx| tx.add_page("1")).unwrap().0;
        let first = match half {
            true => "L1, S1 pushbutton_no, K2 nc, K1 contactor coil, N",
            false => "L1, S1 pushbutton_no, K1 contactor coil, N",
        };
        let circuits: Vec<Vec<Piece>> = [first, "L1, S2 pushbutton_no, K2 contactor coil, N"]
            .iter()
            .map(|l| parse(doc.project(), &c, l))
            .map(|line| line.into_iter().map(|p| p.1.unwrap()).collect())
            .collect();
        let new = doc
            .transact("text", |tx| draw_all(tx, &c, page, &circuits))
            .unwrap()
            .0;
        let coils = pair(doc.project(), &c, &new).unwrap();
        (doc, coils)
    }

    fn check(half: bool, contacts: usize) {
        let c = Catalog::builtin();
        let (mut doc, coils) = drawn(half);
        let run = |doc: &mut Document| {
            doc.transact("lock", |tx| interlock(tx, &c, coils))
                .unwrap()
                .0
        };
        assert_eq!(run(&mut doc), contacts);
        assert_eq!(run(&mut doc), 0, "a second time there is nothing to do");
        let p = doc.project();
        assert!(locked(p, coils[0], coils[1]) && locked(p, coils[1], coils[0]));
        // Each contact is in the line: the button no longer reaches the coil directly.
        let nets = p.netlist();
        for coil in coils {
            let a1 = nets.net_of(Endpoint::pin(coil, 0)).unwrap();
            let above = p
                .symbols()
                .filter(|s| s.symbol.0 == BREAK)
                .filter(|s| (0..2).any(|i| nets.net_of(Endpoint::pin(s.id, i)) == Some(a1)))
                .count();
            assert_eq!(above, 1);
        }
    }

    #[test]
    fn each_coil_gets_a_break_contact_of_the_other_in_its_line() {
        check(false, 2);
    }

    #[test]
    fn a_contact_that_is_there_already_is_not_drawn_again() {
        check(true, 1);
    }

    #[test]
    fn a_contact_in_a_lamp_line_does_not_lock_a_coil() {
        let c = Catalog::builtin();
        let mut doc = Document::new(Project::new("P"));
        let page: PageId = doc.transact("page", |tx| tx.add_page("1")).unwrap().0;
        let circuits: Vec<Vec<Piece>> = [
            "L1, S1 pushbutton_no, K1 contactor coil, N",
            "L1, S2 pushbutton_no, K2 contactor coil, N",
            "L1, K2 nc, P1 lamp, N",
        ]
        .iter()
        .map(|l| parse(doc.project(), &c, l))
        .map(|line| line.into_iter().map(|p| p.1.unwrap()).collect())
        .collect();
        let new = doc
            .transact("text", |tx| draw_all(tx, &c, page, &circuits))
            .unwrap()
            .0;
        let coils: Vec<SymbolId> = suppress::coils(doc.project(), &c, &new);
        let coils = [coils[0], coils[1]];
        let drawn = doc
            .transact("lock", |tx| interlock(tx, &c, coils))
            .unwrap()
            .0;
        assert_eq!(drawn, 2);
    }

    #[test]
    fn coils_without_supplies_are_refused() {
        let c = Catalog::builtin();
        let mut doc = Document::new(Project::new("P"));
        let page: PageId = doc.transact("page", |tx| tx.add_page("1")).unwrap().0;
        let circuits: Vec<Vec<Piece>> = [
            "S1 pushbutton_no, K1 contactor coil",
            "S2 pushbutton_no, K2 contactor coil",
        ]
        .iter()
        .map(|l| parse(doc.project(), &c, l))
        .map(|line| line.into_iter().map(|p| p.1.unwrap()).collect())
        .collect();
        let new = doc
            .transact("text", |tx| draw_all(tx, &c, page, &circuits))
            .unwrap()
            .0;
        let coils = pair(doc.project(), &c, &new).unwrap();
        let e = doc
            .transact("lock", |tx| interlock(tx, &c, coils))
            .unwrap_err();
        assert!(e.to_string().contains("draw the supplies"), "{e}");
    }

    #[test]
    fn a_coil_on_a_plc_output_is_fed() {
        let c = Catalog::builtin();
        let mut doc = Document::new(Project::new("P"));
        let page: PageId = doc.transact("page", |tx| tx.add_page("1")).unwrap().0;
        let circuits: Vec<Vec<Piece>> = ["K1 contactor coil, 0V", "K2 contactor coil, 0V"]
            .iter()
            .map(|l| parse(doc.project(), &c, l))
            .map(|line| line.into_iter().map(|p| p.1.unwrap()).collect())
            .collect();
        let new = doc
            .transact("text", |tx| draw_all(tx, &c, page, &circuits))
            .unwrap()
            .0;
        let coils = pair(doc.project(), &c, &new).unwrap();
        doc.transact("outputs", |tx| {
            for coil in coils {
                let a1 = tx.project().symbol(coil).unwrap().pin_position(0).unwrap();
                let at = Placement::at(Point::new(a1.x, a1.y - 40.0));
                let symbol = c.get("iec/plc/digital_output").unwrap();
                let output = place(tx, page, symbol, at, &PlaceOptions::default())?;
                tx.connect(Endpoint::pin(output, 0), Endpoint::pin(coil, 0))?;
            }
            Ok(())
        })
        .unwrap();
        let drawn = doc
            .transact("lock", |tx| interlock(tx, &c, coils))
            .unwrap()
            .0;
        assert_eq!(drawn, 2);
        let again = doc
            .transact("lock", |tx| interlock(tx, &c, coils))
            .unwrap()
            .0;
        assert_eq!(again, 0);
    }

    #[test]
    fn a_coil_without_a_wire_is_named() {
        let c = Catalog::builtin();
        let (mut doc, coils) = drawn(false);
        let wire = feeding(doc.project(), coils[1]).unwrap();
        doc.transact("cut", |tx| tx.remove(wire)).unwrap();
        let count = doc.project().symbols().count();
        let e = doc
            .transact("lock", |tx| interlock(tx, &c, coils))
            .unwrap_err();
        assert!(e.to_string().contains("-K2 has no wire at A1"), "{e}");
        assert_eq!(doc.project().symbols().count(), count);
        assert_eq!(pair(doc.project(), &c, &coils[..1]), None);
    }
}
