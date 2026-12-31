//! Screws for rails and ducts.

use novo_reports::fixing_screws;

#[test]
fn a_screw_at_each_end_and_none_further_apart_than_the_spacing() {
    assert_eq!(fixing_screws(65.0, 200.0), 2);
    assert_eq!(fixing_screws(200.0, 200.0), 2);
    assert_eq!(fixing_screws(201.0, 200.0), 3);
    assert_eq!(fixing_screws(600.0, 200.0), 4);
    assert_eq!(fixing_screws(0.0, 200.0), 0);
    // The shortest piece there is still needs one screw near each end.
    assert_eq!(fixing_screws(0.5, 200.0), 2);
}

/// A spacing that is no length is not used.
#[test]
fn a_negative_screw_spacing_falls_back_to_the_workshop_figure() {
    use novo_core::{Command, DeviceTag, MountingPlate, Project, RailKind, Value};
    use novo_reports::{MountingHardware, Report};
    let mut p = Project::new("t");
    p.transact("rail", |tx| {
        let cab = tx.add_structure(DeviceTag::parse("+CAB")?, "Cabinet", true)?;
        tx.set_plate(
            cab,
            Some(MountingPlate {
                width: 800.0,
                height: 800.0,
                margin: 0.0,
            }),
        )?;
        tx.execute(Command::AddRail {
            structure: cab,
            x: 0.0,
            y: 100.0,
            length: 600.0,
            kind: RailKind::DinRail,
            vertical: false,
            width: 0.0,
            height: 0.0,
        })?;
        tx.set_info(|info| {
            info.properties
                .insert("cabinet.fixing_spacing_mm".into(), Value::Float(-5.0));
        })
    })
    .unwrap();
    let rows = MountingHardware.generate(&p).sections[0].text_rows();
    assert_eq!(rows[0], ["Rail fixing screw", "4"]);
}
