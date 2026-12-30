//! Wires of a cable end at the cable's entry when the enclosure has named entries
//! (`docs/design/cable-entries.md`); without named entries nothing changes.

use novo_core::{
    CableCore, DeviceTag, Direction, MountingPlate, PinRef, Placement, Point as CorePoint, Project,
    StructureId, SymbolRole, Value, WireId,
};

fn pin(tx: &mut novo_core::Tx<'_>, page: novo_core::PageId, device: novo_core::DeviceId) -> PinRef {
    let symbol = tx
        .place_symbol(
            page,
            "iec/contacts/no",
            Placement::at(CorePoint::new(0.0, 0.0)),
            vec![novo_core::Pin::new("1", 0.0, 0.0).with_direction(Direction::Down)],
            SymbolRole::Device { device, main: true },
        )
        .unwrap();
    PinRef::new(symbol, 0)
}

/// A plate with one placed device and two field devices (another location), each wired to it,
/// the two wires on one cable `-W1` with two cores of 1.5 mm2.
fn project() -> (Project, StructureId, [WireId; 2]) {
    let mut p = Project::new("t");
    let (out, _) = p
        .transact("setup", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CAB1").unwrap(), "", true)?;
            tx.set_plate(
                cab,
                Some(MountingPlate {
                    width: 400.0,
                    height: 400.0,
                    margin: 10.0,
                }),
            )?;
            let part = tx.add_part("ACME", "C1")?;
            tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
            tx.set_property(part, "height_mm", Some(Value::Float(60.0)))?;
            let page = tx.add_page("1")?;
            let inside = tx.add_device(DeviceTag::parse("=A1+CAB1-K1").unwrap(), "")?;
            tx.assign_part(inside, part)?;
            tx.place_device(inside, cab, CorePoint::new(100.0, 100.0), false, None)?;
            let a = pin(tx, page, inside);
            let b = pin(tx, page, inside);
            let f1 = tx.add_device(DeviceTag::parse("=A1+FLD-M1").unwrap(), "")?;
            let f2 = tx.add_device(DeviceTag::parse("=A1+FLD-M2").unwrap(), "")?;
            let (m1, m2) = (pin(tx, page, f1), pin(tx, page, f2));
            let w1 = tx.connect(a, m1)?;
            let w2 = tx.connect(b, m2)?;
            let core = |n: &str, w: WireId| {
                let mut c = CableCore::new(n);
                c.cross_section_mm2 = Some(1.5);
                c.wire = Some(w);
                c
            };
            tx.add_cable(
                DeviceTag::parse("-W1").unwrap(),
                vec![core("1", w1), core("2", w2)],
            )?;
            Ok((cab, [w1, w2]))
        })
        .unwrap();
    (p.clone(), out.0, out.1)
}

fn set_entry(p: &mut Project, cab: StructureId, name: &str, text: &str) {
    p.transact("entry", |tx| {
        tx.set_property(cab, format!("entry.{name}"), Some(Value::Text(text.into())))
    })
    .unwrap();
}

#[test]
fn the_wires_of_a_cable_end_at_its_entry() {
    let (mut p, cab, wires) = project();
    // The estimated cable (two cores of 1.5 mm2) is about 9 mm: M20 holds it.
    set_entry(&mut p, cab, "left", "left 0 100 M20");
    set_entry(&mut p, cab, "bottom", "bottom 300 400 M20");
    let r = novo_routing::model::route_project(&p);
    for w in wires {
        assert_eq!(r.entry_legs.get(&w.raw()), Some(&cab));
    }
    // Both wires use one entry; the one nearest the terminal (100, 100) is the left one.
    assert_eq!(
        r.entry_names.get(&wires[0].raw()).map(String::as_str),
        Some("left")
    );
    assert_eq!(
        r.entry_names.get(&wires[1].raw()).map(String::as_str),
        Some("left")
    );
    let end = r.routes[&wires[0].raw()].points.last().copied().unwrap();
    assert_eq!((end.x, end.y), (0.0, 100.0));
    let a = &r.entry_assignments[&cab];
    assert_eq!(a.entry_of("-W1").unwrap().entry, "left");
}

#[test]
fn a_designers_assignment_wins_over_the_nearest_entry() {
    let (mut p, cab, wires) = project();
    set_entry(&mut p, cab, "left", "left 0 100 M20");
    set_entry(&mut p, cab, "bottom", "bottom 300 400 M20 cables -W1");
    let r = novo_routing::model::route_project(&p);
    assert_eq!(
        r.entry_names.get(&wires[0].raw()).map(String::as_str),
        Some("bottom")
    );
    let end = r.routes[&wires[0].raw()].points.last().copied().unwrap();
    assert_eq!((end.x, end.y), (300.0, 400.0));
}

#[test]
fn a_cable_that_fits_no_entry_is_said_and_its_wires_stay_as_before() {
    let (mut p, cab, wires) = project();
    set_entry(&mut p, cab, "big", "left 0 100 M63");
    let r = novo_routing::model::route_project(&p);
    assert!(r.entry_names.is_empty());
    let a = &r.entry_assignments[&cab];
    assert!(
        a.problems[0].text.contains("fits no free entry"),
        "{:?}",
        a.problems
    );
    // No single entry point is stored either, so the wires stay unrouted as before.
    assert!(!r.entry_legs.contains_key(&wires[0].raw()));
}

#[test]
fn without_named_entries_nothing_changes() {
    let (p, _cab, wires) = project();
    let r = novo_routing::model::route_project(&p);
    assert!(r.entry_names.is_empty() && r.entry_assignments.is_empty());
    assert!(!r.entry_legs.contains_key(&wires[0].raw()));
}

#[test]
fn cables_in_parallel_need_the_opening_for_the_bundle() {
    let (mut p, _, _) = project();
    let cable = p.cables().next().expect("the cable").id;
    let near = novo_routing::Point { x: 0.0, y: 0.0 };
    let one = novo_routing::entry::cable_need(&p, cable, near).unwrap();
    let od = one.od_mm.expect("an estimated diameter");
    // One cable is its own diameter, not rounded up to a whole millimetre.
    assert!(od.fract() > 1e-6, "{od}");
    for (n, factor) in [(2, 2.0), (3, 2.155), (4, 2.414), (7, 3.0)] {
        p.transact("parallel", |tx| {
            tx.set_property(cable, "parallel", Some(Value::Int(n)))
        })
        .unwrap();
        let need = novo_routing::entry::cable_need(&p, cable, near).unwrap();
        assert_eq!(need.od_mm, Some((od * factor).ceil()), "{n} cables");
    }
}
