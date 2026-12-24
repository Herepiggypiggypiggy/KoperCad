//! Holes and cut-outs of parts that the drilling plan leaves out are Issues
//! rows: pattern text that cannot be read, a size no part has, a position off
//! the plate.

use novo_checks::{ProblemKind, Severity, check};
use novo_core::*;

fn tag(text: &str) -> DeviceTag {
    DeviceTag::parse(text).unwrap()
}

/// A 300 x 300 plate with -K1 carrying a part with the given `hole_pattern`
/// (and nothing else machined).
fn cabinet(holes: Option<&str>) -> Project {
    let mut project = Project::new("Machining");
    project
        .transact("build", |tx| {
            let page = tx.add_page("1")?;
            let cab = tx.add_structure(tag("+CAB1"), "", true)?;
            tx.set_plate(
                cab,
                Some(MountingPlate {
                    width: 300.0,
                    height: 300.0,
                    margin: 10.0,
                }),
            )?;
            let d = tx.add_device(tag("-K1"), "")?;
            tx.place_symbol(
                page,
                "iec/contacts/no",
                Placement::at(Point::new(10.0, 10.0)),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::Device {
                    device: d,
                    main: true,
                },
            )?;
            tx.place_device(d, cab, Point::new(20.0, 20.0), false, None)?;
            let part = tx.add_part("ACME", "C1")?;
            tx.set_property(part, "depth_mm", Some(Value::Float(50.0)))?;
            tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
            tx.set_property(part, "height_mm", Some(Value::Float(90.0)))?;
            if let Some(h) = holes {
                tx.set_property(part, "hole_pattern", Some(Value::Text(h.into())))?;
            }
            tx.assign_part(d, part)?;
            Ok(())
        })
        .unwrap();
    project
}

fn rows(project: &Project) -> Vec<(Severity, String)> {
    check(project)
        .into_iter()
        .filter(|p| p.kind == ProblemKind::MachiningData)
        .map(|p| (p.severity, p.message))
        .collect()
}

#[test]
fn a_sane_pattern_makes_no_row() {
    assert!(rows(&cabinet(Some("5,5,4.2;40,85,4.2"))).is_empty());
    assert!(rows(&cabinet(None)).is_empty());
}

#[test]
fn an_unreadable_entry_is_a_warning_naming_the_device() {
    let found = rows(&cabinet(Some("5,5,4.2;abc")));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, Severity::Warning);
    assert!(found[0].1.contains("-K1") && found[0].1.contains("abc"));
}

#[test]
fn a_hole_far_off_the_plate_is_an_error() {
    let found = rows(&cabinet(Some("5,5,4.2;9999,5,4.2")));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, Severity::Error);
    assert!(found[0].1.contains("left out of the drilling plan"));
}
