//! The cable entry checks (`docs/design/cable-entries.md`).

use novo_checks::ProblemKind;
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
fn a_cable_that_does_not_fit_its_entry_or_fits_none_is_a_problem() {
    let (mut p, cab, _wires) = project();
    // No named entries: nothing is said.
    assert!(
        novo_checks::check(&p)
            .iter()
            .all(|x| x.kind != ProblemKind::CableEntry)
    );
    // The cable (about 6 mm) is named in an entry of M63: it does not fit.
    set_entry(&mut p, cab, "big", "left 0 100 M63 cables -W1");
    let found: Vec<_> = novo_checks::check(&p)
        .into_iter()
        .filter(|x| x.kind == ProblemKind::CableEntry)
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].message.contains("does not fit"),
        "{}",
        found[0].message
    );
}

#[test]
fn an_entry_off_the_plate_or_unreadable_is_a_problem() {
    let (mut p, cab, _wires) = project();
    set_entry(&mut p, cab, "far", "left 900 100 M16");
    set_entry(&mut p, cab, "bad", "nowhere");
    let texts: Vec<String> = novo_checks::check(&p)
        .into_iter()
        .filter(|x| x.kind == ProblemKind::CableEntry)
        .map(|x| x.message)
        .collect();
    assert!(
        texts
            .iter()
            .any(|t| t.contains("outside the 400 x 400 mm plate")),
        "{texts:?}"
    );
    assert!(texts.iter().any(|t| t.contains("entry.bad")), "{texts:?}");
}
