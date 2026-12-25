use novo_core::{Command, DeviceTag, MountingPlate, Project, RailKind, Value};
use novo_reports::{Report, SpareSpace};

#[test]
fn a_rail_lists_what_its_devices_leave_free() {
    let mut p = Project::new("t");
    p.transact("setup", |tx| {
        let cab = tx.add_structure(DeviceTag::parse("+CAB1").unwrap(), "Cabinet", true)?;
        tx.set_plate(
            cab,
            Some(MountingPlate {
                width: 600.0,
                height: 800.0,
                margin: 10.0,
            }),
        )?;
        tx.execute(Command::AddRail {
            structure: cab,
            x: 20.0,
            y: 100.0,
            length: 500.0,
            kind: RailKind::DinRail,
            vertical: false,
            width: 0.0,
            height: 0.0,
        })?;
        let part = tx.add_part("ACME", "C1")?;
        tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
        tx.set_property(part, "height_mm", Some(Value::Float(90.0)))?;
        Ok(())
    })
    .unwrap();
    let out = SpareSpace.generate(&p);
    let rails = &out.sections[0];
    assert!(
        rails.title.starts_with("+CAB1 DIN rails"),
        "{}",
        rails.title
    );
    let row = &rails.text_rows()[0];
    // 500 long, nothing on it, 10 mm kept at each end.
    assert_eq!(row[2..], ["500", "0", "480", "96"]);
}
