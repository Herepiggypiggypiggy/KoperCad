//! Place all with a full plate: the rest moves to a next cabinet.

use novo_core::{CabinetPlacement, DeviceTag, Project, Value};

use crate::actions::Action;
use crate::app::cabinet::Ask;
use crate::app::gate1_tests::Drive;

fn project(d: &Drive) -> &Project {
    d.app.backend.document().unwrap().project()
}

#[test]
fn a_full_plate_at_its_biggest_moves_the_rest_to_a_next_cabinet() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Big devices", |tx| {
            tx.add_structure(DeviceTag::parse("+CAB").unwrap(), "", true)?;
            let big = tx.add_part("ACME", "Big")?;
            tx.set_property(big, "width_mm", Some(Value::Float(400.0)))?;
            tx.set_property(big, "height_mm", Some(Value::Float(400.0)))?;
            for n in 1..=60 {
                let device = tx.add_device(DeviceTag::parse(&format!("+CAB-K{n}")).unwrap(), "")?;
                tx.assign_part(device, big)?;
            }
            Ok(())
        })
        .unwrap();
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    d.app
        .cabinet_ask(Ask::PlaceEveryPanel, Some(cab), None, &[]);
    d.frame();
    let cabinets = project(&d).structures().filter(|s| s.enclosure).count();
    let texts: Vec<_> = d.app.messages().iter().map(|m| m.text.clone()).collect();
    assert!(cabinets >= 2, "{cabinets} cabinets {texts:?}");
    assert_eq!(
        project(&d).all::<CabinetPlacement>().count(),
        60,
        "{cabinets} {texts:?}"
    );
    let tags: Vec<_> = project(&d)
        .structures()
        .map(|s| s.tag.to_string())
        .collect();
    assert!(tags.contains(&"+CAB2".to_owned()), "{tags:?}");
}

fn fixture_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../qa/fixtures/cabinet-field-overflow.novo")
}

/// Rewrites the fixture: `cargo test -p novo-app write_overflow_fixture -- --ignored`.
/// A cabinet +CAB with a PT100, a battery, a generator and 60 large relays.
#[test]
#[ignore = "writes qa/fixtures/cabinet-field-overflow.novo"]
fn write_overflow_fixture() {
    use crate::backend::ProjectBackend;
    use novo_core::{Pin, Placement, Point, SymbolRole};
    let mut backend = crate::backend::StorageBackend::default();
    backend.new_project("Field and overflow (QA)").unwrap();
    backend
        .document_mut()
        .unwrap()
        .transact("Fixture", |tx| {
            tx.add_structure(DeviceTag::parse("+CAB").unwrap(), "Cabinet", true)?;
            let page = tx.add_page("P1")?;
            let big = tx.add_part("ACME", "Relay box")?;
            tx.set_property(big, "width_mm", Some(Value::Float(400.0)))?;
            tx.set_property(big, "height_mm", Some(Value::Float(400.0)))?;
            for n in 1..=60 {
                let device = tx.add_device(DeviceTag::parse(&format!("+CAB-K{n}")).unwrap(), "")?;
                tx.assign_part(device, big)?;
            }
            for (tag, key) in [
                ("+CAB-B1", "iec/sensors/pt100"),
                ("+CAB-G1", "iec/sources/battery"),
                ("+CAB-G2", "iec/motors/generator_3ph"),
            ] {
                let device = tx.add_device(DeviceTag::parse(tag).unwrap(), "")?;
                tx.place_symbol(
                    page,
                    key,
                    Placement::at(Point::new(40.0, 40.0)),
                    vec![Pin::new("1", 0.0, 0.0)],
                    SymbolRole::Device { device, main: true },
                )?;
            }
            Ok(())
        })
        .unwrap();
    let path = fixture_path();
    let _ = std::fs::remove_file(&path);
    backend.save(&path).unwrap();
}

/// Twenty other panels wait in the queue when the first one overflows: only
/// the cabinets added count against the cap, not the panels waiting.
#[test]
fn waiting_panels_do_not_use_up_the_overflow_cap() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Many panels", |tx| {
            let huge = tx.add_part("ACME", "Huge")?;
            tx.set_property(huge, "width_mm", Some(Value::Float(1200.0)))?;
            tx.set_property(huge, "height_mm", Some(Value::Float(1200.0)))?;
            let small = tx.add_part("ACME", "Small")?;
            tx.set_property(small, "width_mm", Some(Value::Float(40.0)))?;
            tx.set_property(small, "height_mm", Some(Value::Float(40.0)))?;
            tx.add_structure(DeviceTag::parse("+A1").unwrap(), "", true)?;
            for n in 1..=10 {
                let device = tx.add_device(DeviceTag::parse(&format!("+A1-K{n}")).unwrap(), "")?;
                tx.assign_part(device, huge)?;
            }
            for c in 2..=22 {
                tx.add_structure(DeviceTag::parse(&format!("+B{c}")).unwrap(), "", true)?;
                let device = tx.add_device(DeviceTag::parse(&format!("+B{c}-K1")).unwrap(), "")?;
                tx.assign_part(device, small)?;
            }
            Ok(())
        })
        .unwrap();
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(&d)
        .structures()
        .find(|s| s.tag.to_string() == "+A1")
        .unwrap()
        .id;
    d.app
        .cabinet_ask(Ask::PlaceEveryPanel, Some(cab), None, &[]);
    d.frame();
    let texts: Vec<_> = d.app.messages().iter().map(|m| m.text.clone()).collect();
    assert_eq!(
        project(&d).all::<CabinetPlacement>().count(),
        10 + 21,
        "every device placed: {texts:?}"
    );
}

#[test]
fn the_result_of_place_all_removes_an_earlier_not_placed_notice() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    d.app.message(
        crate::app::Level::Warning,
        "Not placed: 59 devices (no room left on the plate)",
    );
    d.app
        .cabinet_ask(Ask::PlaceEveryPanel, Some(cab), None, &[]);
    d.frame();
    let stale: Vec<_> = d
        .app
        .messages()
        .iter()
        .filter(|m| !m.dismissed && m.text.starts_with("Not placed"))
        .collect();
    assert!(stale.is_empty(), "{stale:?}");
}

#[test]
fn a_second_place_all_with_devices_that_cannot_fit_leaves_one_clear_line() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Huge devices", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CAB").unwrap(), "", true)?;
            let plate = novo_core::MountingPlate {
                width: 400.0,
                height: 500.0,
                margin: 10.0,
            };
            novo_layout::model::set_plate(tx, cab, plate)?;
            let huge = tx.add_part("ACME", "Huge")?;
            tx.set_property(huge, "width_mm", Some(Value::Float(4000.0)))?;
            tx.set_property(huge, "height_mm", Some(Value::Float(4000.0)))?;
            for n in 1..=3 {
                let device = tx.add_device(DeviceTag::parse(&format!("+CAB-K{n}")).unwrap(), "")?;
                tx.assign_part(device, huge)?;
            }
            Ok(())
        })
        .unwrap();
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    for _ in 0..2 {
        let layout = novo_layout::model::load(project(&d), cab);
        let cands = novo_layout::model::candidates(project(&d), cab);
        d.app.cabinet_ask(Ask::PlaceAll, Some(cab), layout, &cands);
        d.frame();
    }
    let shown: Vec<_> = d
        .app
        .messages()
        .iter()
        .filter(|m| !m.dismissed)
        .map(|m| m.text.clone())
        .collect();
    let not_placed = shown.iter().filter(|t| t.starts_with("Not placed")).count();
    assert!(not_placed <= 1, "{shown:?}");
    let all: Vec<_> = d
        .app
        .messages()
        .iter()
        .map(|m| (m.dismissed, m.text.clone()))
        .collect();
    assert!(!shown.is_empty(), "the second answer is on screen {all:?}");
}

/// Rewrites the fixture: `cargo test -p novo-app write_long_tag_fixture -- --ignored`.
/// A cabinet +CAB with a plate and four devices, one with an 80 character tag.
#[test]
#[ignore = "writes qa/fixtures/cabinet-long-tag.novo"]
fn write_long_tag_fixture() {
    use crate::backend::ProjectBackend;
    let mut backend = crate::backend::StorageBackend::default();
    backend.new_project("Long tag (QA)").unwrap();
    backend
        .document_mut()
        .unwrap()
        .transact("Fixture", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CAB").unwrap(), "Cabinet", true)?;
            novo_layout::model::set_plate(
                tx,
                cab,
                novo_core::MountingPlate {
                    width: 800.0,
                    height: 1000.0,
                    margin: 10.0,
                },
            )?;
            let part = tx.add_part("ACME", "Relay")?;
            tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
            tx.set_property(part, "height_mm", Some(Value::Float(80.0)))?;
            let long = format!("+CAB-K{}", "X".repeat(74));
            for tag in [
                "+CAB-K1".to_owned(),
                "+CAB-K2".to_owned(),
                long,
                "+CAB-K4".to_owned(),
            ] {
                let device = tx.add_device(DeviceTag::parse(&tag).unwrap(), "")?;
                tx.assign_part(device, part)?;
            }
            Ok(())
        })
        .unwrap();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../qa/fixtures/cabinet-long-tag.novo");
    let _ = std::fs::remove_file(&path);
    backend.save(&path).unwrap();
}
