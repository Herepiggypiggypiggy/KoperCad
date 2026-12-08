//! Writes `qa/fixtures/cabinet-cable-entry-issue.novo`: a cabinet +CAB1 with one device on the
//! plate, two field devices wired to it through one 4G1.5 cable `-W1` (about 10 mm, an estimate)
//! and a single M12 entry that is too small for it, for the scenarios that show the "Cable entry"
//! problem in the Issues list.
//!
//! `cargo run -p novo-tests --example cable_entry_issue_fixture -- qa/fixtures/cabinet-cable-entry-issue.novo`

use novo_core::{
    CableCore, DeviceTag, Direction, MountingPlate, Pin, PinRef, Placement, Point, Project,
    SymbolRole, Value,
};

fn pin(
    tx: &mut novo_core::Tx<'_>,
    page: novo_core::PageId,
    device: novo_core::DeviceId,
) -> PinRef {
    let symbol = tx
        .place_symbol(
            page,
            "iec/contacts/no",
            Placement::at(Point::new(0.0, 0.0)),
            vec![Pin::new("1", 0.0, 0.0).with_direction(Direction::Down)],
            SymbolRole::Device { device, main: true },
        )
        .unwrap();
    PinRef::new(symbol, 0)
}

fn main() {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "cabinet-cable-entry-issue.novo".into());
    let mut p = Project::new("Cable entry issue");
    p.transact("setup", |tx| {
        let cab = tx.add_structure(DeviceTag::parse("+CAB1").unwrap(), "Cabinet", true)?;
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
        tx.place_device(inside, cab, Point::new(100.0, 100.0), false, None)?;
        let a = pin(tx, page, inside);
        let b = pin(tx, page, inside);
        let f1 = tx.add_device(DeviceTag::parse("=A1+FLD-M1").unwrap(), "")?;
        let f2 = tx.add_device(DeviceTag::parse("=A1+FLD-M2").unwrap(), "")?;
        let (m1, m2) = (pin(tx, page, f1), pin(tx, page, f2));
        let w1 = tx.connect(a, m1)?;
        let w2 = tx.connect(b, m2)?;
        let core = |n: &str, w| {
            let mut c = CableCore::new(n);
            c.cross_section_mm2 = Some(1.5);
            c.wire = w;
            c
        };
        tx.add_cable(
            DeviceTag::parse("-W1").unwrap(),
            vec![
                core("1", Some(w1)),
                core("2", Some(w2)),
                core("3", None),
                core("4", None),
            ],
        )?;
        tx.set_property(
            cab,
            "entry.left",
            Some(Value::Text("left 0 100 M12".into())),
        )?;
        Ok(())
    })
    .unwrap();
    novo_storage::ProjectFile::create(std::path::Path::new(&out), &p).expect("save");
    println!("wrote {out}");
}
