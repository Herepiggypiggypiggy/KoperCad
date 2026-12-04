//! Cabinet canvas tests: fixtures.

use super::*;

/// Rewrites the fixture: `cargo test -p novo-app write_sites_fixture -- --ignored`.
#[test]
#[ignore = "writes qa/fixtures/cabinet-sites.novo"]
fn write_sites_fixture() {
    use crate::backend::ProjectBackend;
    let mut backend = crate::backend::StorageBackend::default();
    backend.new_project("Cabinet sites (QA)").unwrap();
    build_sites_fixture(backend.document_mut().unwrap());
    let path = sites_fixture_path();
    let _ = std::fs::remove_file(&path);
    backend.save(&path).unwrap();
}

#[test]
fn the_committed_sites_fixture_has_a_motor_on_the_plate_and_four_devices_to_place() {
    use crate::backend::ProjectBackend;
    let path = sites_fixture_path();
    assert!(path.exists(), "run write_sites_fixture");
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join("fixture.novo");
    std::fs::copy(&path, &copy).unwrap();
    let mut backend = crate::backend::StorageBackend::default();
    backend.open(&copy).unwrap();
    let project = backend.document().unwrap().project();
    let cab = project.structures().find(|s| s.enclosure).unwrap().id;
    assert_eq!(novo_layout::model::candidates(project, cab).len(), 4);
    let layout = novo_layout::model::load(project, cab).unwrap();
    assert_eq!(layout.placements.len(), 1);
    let problems = novo_checks::check(project);
    assert!(
        problems
            .iter()
            .any(|p| p.kind == novo_checks::ProblemKind::FieldDeviceInCabinet)
    );
}

/// Rewrites the fixtures: `cargo test -p novo-app write_plate_follow_fixtures -- --ignored`.
#[test]
#[ignore = "writes qa/fixtures/plate-follow-*.novo"]
fn write_plate_follow_fixtures() {
    use crate::backend::ProjectBackend;
    for (name, title, with_plate) in [
        (
            "plate-follow-none.novo",
            "Cabinet without plate (QA)",
            false,
        ),
        (
            "plate-follow-rail.novo",
            "Cabinet with rail and duct (QA)",
            true,
        ),
    ] {
        let mut backend = crate::backend::StorageBackend::default();
        backend.new_project(title).unwrap();
        build_plate_follow_fixture(backend.document_mut().unwrap(), with_plate);
        let path = plate_follow_fixture_path(name);
        let _ = std::fs::remove_file(&path);
        backend.save(&path).unwrap();
    }
}

#[test]
fn the_committed_plate_follow_fixtures_have_no_plate_and_a_full_width_rail() {
    use crate::backend::ProjectBackend;
    for (name, with_plate) in [
        ("plate-follow-none.novo", false),
        ("plate-follow-rail.novo", true),
    ] {
        let path = plate_follow_fixture_path(name);
        assert!(path.exists(), "run write_plate_follow_fixtures");
        let dir = tempfile::tempdir().unwrap();
        let copy = dir.path().join("fixture.novo");
        std::fs::copy(&path, &copy).unwrap();
        let mut backend = crate::backend::StorageBackend::default();
        backend.open(&copy).unwrap();
        let project = backend.document().unwrap().project();
        let cab = project.structures().find(|s| s.enclosure).unwrap().id;
        let layout = novo_layout::model::load(project, cab);
        assert_eq!(layout.is_some(), with_plate, "{name}");
        if let Some(layout) = layout {
            assert!(layout.rails.iter().any(|r| (r.length - 580.0).abs() < 0.5));
        }
    }
}

#[test]
fn the_devices_left_out_of_the_sizing_are_listed_in_natural_order() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_cabinet(&mut d);
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Field motors", |tx| {
            for tag in ["=A1+CAB1-M10", "=A1+CAB1-M2", "=A1+CAB1-M1"] {
                let device = tx.add_device(DeviceTag::parse(tag).unwrap(), "")?;
                tx.set_property(
                    device,
                    novo_layout::site::SITE_KEY,
                    Some(Value::Text("field".to_owned())),
                )?;
            }
            Ok(())
        })
        .unwrap();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    let left = novo_layout::sizing_model::left_out(project(&d), cab);
    assert_eq!(left.field, ["-M1", "-M2", "-M10"], "-M2 before -M10");
}

/// Rewrites the fixture: `cargo test -p novo-app write_overflow_fixture -- --ignored`.
#[test]
#[ignore = "writes qa/fixtures/cabinet-overflow.novo"]
fn write_overflow_fixture() {
    use crate::backend::ProjectBackend;
    let mut backend = crate::backend::StorageBackend::default();
    backend.new_project("Cabinet overflow (QA)").unwrap();
    build_overflow_fixture(backend.document_mut().unwrap());
    let path = overflow_fixture_path();
    let _ = std::fs::remove_file(&path);
    backend.save(&path).unwrap();
}

#[test]
fn the_overflow_fixture_does_not_fit_and_moves_to_a_new_cabinet() {
    let mut doc = novo_core::Document::new(novo_core::Project::new("t"));
    build_overflow_fixture(&mut doc);
    let cab = doc.project().structures().find(|s| s.enclosure).unwrap().id;
    let layout = novo_layout::model::load(doc.project(), cab).unwrap();
    let plan = crate::app::cabinet::rules::plan(
        doc.project(),
        cab,
        &layout,
        &novo_layout::rules::RuleSet::standard(),
    )
    .0;
    assert!(!plan.unplaced.is_empty());
    let ids = plan.unplaced.clone();
    let mut made = None;
    doc.transact("move", |tx| {
        made = novo_layout::model::move_to_new_cabinet(tx, cab, &ids)?;
        Ok(())
    })
    .unwrap();
    let (_, tag, moved) = made.unwrap();
    assert_eq!((tag.location, moved), (vec!["CP1_2".to_owned()], ids.len()));
}
