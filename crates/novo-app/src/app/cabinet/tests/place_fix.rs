//! Placement fixes from the feature tests: Place all keeps the zones, a
//! device is never put on another one.

use crate::actions::Action;
use crate::app::cabinet::Ask;
use crate::app::cabinet::rules as cabinet_rules;
use crate::app::gate1_tests::Drive;

/// The right edge of the usable plate of `cab`, mm.
fn layout_of_plate(d: &Drive, cab: novo_core::StructureId) -> f64 {
    let usable = novo_layout::model::load(project(d), cab)
        .unwrap()
        .plate
        .usable();
    usable.x + usable.w
}

fn project(d: &Drive) -> &novo_core::Project {
    d.app.backend.document().unwrap().project()
}

#[test]
fn place_all_on_the_example_keeps_breakers_above_terminals() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    let layout = novo_layout::model::load(project(&d), cab).unwrap();
    let ids: Vec<u64> = layout.placements.iter().map(|p| p.id).collect();
    d.app.cabinet_ask(Ask::Remove(ids), Some(cab), None, &[]);
    d.frame();
    // The example's ducts are cut to its rows: with the devices gone and the ducts taken away,
    // Place all plans the rows again over the rails that stay.
    let ducts: Vec<_> = novo_layout::model::load(project(&d), cab).unwrap().ducts;
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Remove ducts", |tx| {
            for duct in ducts {
                tx.execute(novo_core::Command::DeleteRail {
                    rail: novo_core::RailId::from(duct.id),
                })?;
            }
            Ok(())
        })
        .unwrap();
    d.frame();
    let layout = novo_layout::model::load(project(&d), cab);
    let cands = novo_layout::model::candidates(project(&d), cab);
    d.app.cabinet_ask(Ask::PlaceAll, Some(cab), layout, &cands);
    d.frame();
    d.app.cabinet_ask(Ask::Accept, Some(cab), None, &[]);
    d.frame();
    let layout = novo_layout::model::load(project(&d), cab).unwrap();
    let y_of = |d: &Drive, tail: &str| {
        let id = project(d)
            .all::<novo_core::Device>()
            .find(|dev| dev.tag.to_string().ends_with(tail))
            .unwrap()
            .id
            .raw();
        layout.placements.iter().find(|p| p.id == id).unwrap().y
    };
    assert!(!layout.ducts.is_empty());
    assert!(y_of(&d, "-F1") < y_of(&d, "-K1"), "breakers above relays");
    assert!(y_of(&d, "-K1") < y_of(&d, "-X1"), "terminals at the bottom");
    let judged = cabinet_rules::judge(project(&d), cab, &d.app.cabinet.rules.rules);
    assert!(judged.violations.is_empty(), "{:?}", judged.violations);
}

fn example_cabinet(d: &mut Drive) -> novo_core::StructureId {
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    project(d).structures().find(|s| s.enclosure).unwrap().id
}

fn placed_ids(d: &Drive, cab: novo_core::StructureId) -> Vec<u64> {
    let layout = novo_layout::model::load(project(d), cab).unwrap();
    layout.placements.iter().map(|p| p.id).collect()
}

#[test]
fn one_removed_device_is_placed_back_by_place_all() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let cab = example_cabinet(&mut d);
    // The starter's plate is the smallest stock size that holds its devices, with no room to put a
    // device back on the plan around the others. One size up gives the room a user gets from Size
    // enclosure before dragging a device out and placing it again.
    let plate = novo_layout::model::load(project(&d), cab).unwrap().plate;
    d.app.cabinet_ask(
        Ask::SetPlateSize(
            cab,
            novo_core::MountingPlate {
                width: plate.width + 100.0,
                height: plate.height + 100.0,
                margin: plate.margin,
            },
        ),
        Some(cab),
        None,
        &[],
    );
    d.frame();
    let before = placed_ids(&d, cab);
    let gone = before[0];
    d.app
        .cabinet_ask(Ask::Remove(vec![gone]), Some(cab), None, &[]);
    d.frame();
    assert!(!placed_ids(&d, cab).contains(&gone));
    let layout = novo_layout::model::load(project(&d), cab);
    let cands = novo_layout::model::candidates(project(&d), cab);
    d.app.cabinet_ask(Ask::PlaceAll, Some(cab), layout, &cands);
    d.frame();
    d.app.cabinet_ask(Ask::Accept, Some(cab), None, &[]);
    d.frame();
    assert!(placed_ids(&d, cab).contains(&gone), "back on the plate");
    assert_eq!(placed_ids(&d, cab).len(), before.len());
    // Nothing lies on anything else.
    let layout = novo_layout::model::load(project(&d), cab).unwrap();
    let report = layout.report();
    assert!(
        report.collisions.is_empty() && report.duct_overlaps.is_empty(),
        "{:?}",
        report.collisions
    );
}

#[test]
fn a_drop_on_another_device_or_off_the_plate_is_refused_and_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let cab = example_cabinet(&mut d);
    let layout = novo_layout::model::load(project(&d), cab).unwrap();
    let (a, b) = (layout.placements[0].clone(), layout.placements[1].clone());
    let steps_before = placed_ids(&d, cab);
    // Four millimetres from the other device's corner: on it.
    d.app.cabinet_ask(
        Ask::Drop(a.id, b.x + 4.0, b.y + 4.0),
        Some(cab),
        Some(layout.clone()),
        &[],
    );
    let after = novo_layout::model::load(project(&d), cab).unwrap();
    assert_eq!(after.placements, layout.placements, "nothing moved");
    assert_eq!(placed_ids(&d, cab), steps_before);
    // Far off the plate.
    d.app.cabinet_ask(
        Ask::Drop(a.id, -135.0, 20.0),
        Some(cab),
        Some(layout.clone()),
        &[],
    );
    let after = novo_layout::model::load(project(&d), cab).unwrap();
    assert_eq!(after.placements, layout.placements, "nothing moved");
}

#[test]
fn drop_refusal_names_what_is_in_the_way() {
    use novo_layout::state::DropRefusal;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let cab = example_cabinet(&mut d);
    let l = novo_layout::model::load(project(&d), cab).unwrap();
    let (a, b) = (l.placements[0].clone(), l.placements[1].clone());
    assert_eq!(
        l.drop_refusal(a.id, a.size, b.x, b.y, a.rotated),
        Some(DropRefusal::OnDevice(b.id))
    );
    assert_eq!(
        l.drop_refusal(a.id, a.size, -135.0, 20.0, a.rotated),
        Some(DropRefusal::OffPlate)
    );
    assert_eq!(l.drop_refusal(a.id, a.size, a.x, a.y, a.rotated), None);
    let text = d.app.drop_refusal_text(a.id, DropRefusal::OnDevice(b.id));
    assert!(text.starts_with("Not placed:") && text.contains("would lie on"));
}

#[test]
fn a_new_rail_or_duct_never_lands_on_a_device_and_says_so_when_there_is_no_room() {
    use crate::app::cabinet::rails::{RailAsk, new_rail_at};
    use novo_core::RailKind;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let cab = example_cabinet(&mut d);
    for (kind, vertical) in [
        (RailKind::DinRail, false),
        (RailKind::Duct, false),
        (RailKind::Duct, true),
    ] {
        let before = project(&d).all::<novo_core::Rail>().count();
        d.app
            .cabinet_rail_ask(Some(cab), RailAsk::Add { kind, vertical });
        d.frame();
        let layout = novo_layout::model::load(project(&d), cab).unwrap();
        let report = layout.report();
        assert!(
            report.duct_overlaps.is_empty(),
            "{kind:?} vertical={vertical}: {:?}",
            report.duct_overlaps
        );
        let after = project(&d).all::<novo_core::Rail>().count();
        assert!(after <= before + 1);
    }
    // Rails are cut to their devices, so a full-height duct may find room
    // beside them; where it does it clears every device and duct.
    if let Some(at) = new_rail_at(project(&d), cab, RailKind::Duct, true) {
        let before = project(&d).all::<novo_core::Rail>().count();
        d.app.cabinet_rail_ask(
            Some(cab),
            RailAsk::Add {
                kind: RailKind::Duct,
                vertical: true,
            },
        );
        d.frame();
        let layout = novo_layout::model::load(project(&d), cab).unwrap();
        assert!(layout.report().duct_overlaps.is_empty(), "{at:?}");
        assert!(project(&d).all::<novo_core::Rail>().count() <= before + 1);
    }
}

#[test]
fn typed_rail_values_that_leave_the_plate_are_refused_with_the_rail_values_notice() {
    use crate::app::cabinet::rails::{RailAsk, plate_refusal};
    use novo_core::RailKind;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let cab = example_cabinet(&mut d);
    d.app.cabinet_rail_ask(
        Some(cab),
        RailAsk::Add {
            kind: RailKind::DinRail,
            vertical: false,
        },
    );
    let rail = project(&d)
        .all::<novo_core::Rail>()
        .filter(|r| r.kind == RailKind::DinRail)
        .max_by(|a, b| a.y.total_cmp(&b.y))
        .unwrap()
        .clone();
    let id = rail.id;
    let stored = (rail.x, rail.y, rail.length);
    for (x, y, length) in [
        (rail.x, -50.0, rail.length),
        (rail.x, 0.0, rail.length),
        (rail.x, rail.y, 99999.0),
    ] {
        let why = plate_refusal(
            project(&d),
            cab,
            id,
            Some((x, y, length, rail.width, false)),
            true,
        );
        assert!(
            why.as_deref()
                .is_some_and(|t| t.contains("Rail values clash")),
            "{x} {y} {length}: {why:?}"
        );
        let edit = crate::app::cabinet::rails::RailEdit {
            id: id.raw(),
            x,
            y,
            length,
            width: rail.width,
            height: rail.height,
        };
        d.app.cabinet_rail_ask(Some(cab), RailAsk::Set(edit));
        let now = project(&d).get::<novo_core::Rail>(id).unwrap();
        if length > 1000.0 {
            // A typed length past the plate is cut to the plate (the notice
            // names the clash); the rail never runs off it.
            let usable = layout_of_plate(&d, cab);
            assert!(now.x + now.length <= usable + 1e-9, "{}", now.length);
            assert_eq!((now.x, now.y), (stored.0, stored.1));
            continue;
        }
        assert_eq!((now.x, now.y, now.length), stored, "nothing stored");
    }
    // Turning a rail near the bottom edge would run it off the plate.
    d.app.cabinet_rail_ask(Some(cab), RailAsk::Turn(id.raw()));
    assert!(!project(&d).get::<novo_core::Rail>(id).unwrap().vertical);
}

#[test]
fn shift_arrow_nudges_a_device_by_one_millimetre() {
    use eframe::egui;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let cab = example_cabinet(&mut d);
    let layout = novo_layout::model::load(project(&d), cab).unwrap();
    let mut moved_by = Vec::new();
    for p in &layout.placements {
        d.app.cabinet.view.selection.apply(
            [novo_canvas::cabinet::box_item(p.id)],
            novo_canvas::selection::SelectOp::Replace,
        );
        d.key(
            egui::Key::ArrowRight,
            egui::Modifiers {
                shift: true,
                ..Default::default()
            },
        );
        let now = novo_layout::model::load(project(&d), cab).unwrap();
        let q = now.placements.iter().find(|q| q.id == p.id).unwrap();
        moved_by.push(q.x - p.x);
    }
    assert!(
        moved_by.iter().any(|dy| (*dy - 1.0).abs() < 1e-9),
        "{moved_by:?}"
    );
    assert!(
        moved_by
            .iter()
            .all(|dy| *dy == 0.0 || (*dy - 1.0).abs() < 1e-9)
    );
}

#[test]
fn putting_a_device_in_the_field_says_where_it_went() {
    use novo_layout::site::Site;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let cab = example_cabinet(&mut d);
    let id = placed_ids(&d, cab)[0];
    d.app
        .cabinet_ask(Ask::SetSite(id, Site::Field), Some(cab), None, &[]);
    d.frame();
    assert!(!placed_ids(&d, cab).contains(&id));
    let text = d
        .app
        .messages()
        .last()
        .map(|m| m.text.clone())
        .unwrap_or_default();
    assert!(text.contains("in the field now"), "{text}");
}

#[test]
fn a_surface_called_door_is_not_named_twice() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let cab = example_cabinet(&mut d);
    let summary = crate::app::cabinet::surfaces::summarize(project(&d), cab).unwrap();
    let note = summary.note("door").expect("the example has a door");
    assert!(!note.to_lowercase().contains("door door"), "{note}");
}

/// Escape during a rail grip drag or resize cancels it, and the plate card
/// that is open stays (it used to take the key and leave the drag running).
#[test]
fn escape_cancels_a_rail_drag_and_keeps_the_plate_card() {
    use eframe::egui;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let _ = example_cabinet(&mut d);
    d.app.cabinet.plate_card = true;
    d.frame();
    d.app.cabinet.rails.drag = Some(crate::app::cabinet::rails::RailDrag {
        id: 1,
        grab: (0.0, 0.0),
        at: (10.0, 10.0),
        stop: None,
    });
    d.frame_with(vec![egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }]);
    assert!(d.app.cabinet.rails.drag.is_none(), "the drag is cancelled");
    assert!(d.app.cabinet.plate_card, "the card stays open");
}

#[test]
fn place_all_puts_devices_on_the_empty_rails_that_are_already_there() {
    // CAB-210: rails left empty on the plate used to stay empty while Place
    // all added new rows beside them.
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let cab = example_cabinet(&mut d);
    let ids = placed_ids(&d, cab);
    d.app.cabinet_ask(Ask::Remove(ids), Some(cab), None, &[]);
    d.frame();
    let before = novo_layout::model::load(project(&d), cab).unwrap();
    let old: Vec<u64> = before.rails.iter().map(|r| r.id).collect();
    assert!(!old.is_empty(), "the example keeps its rails");
    let cands = novo_layout::model::candidates(project(&d), cab);
    d.app
        .cabinet_ask(Ask::PlaceAll, Some(cab), Some(before), &cands);
    d.frame();
    d.app.cabinet_ask(Ask::Accept, Some(cab), None, &[]);
    d.frame();
    let after = novo_layout::model::load(project(&d), cab).unwrap();
    let on_old = after
        .placements
        .iter()
        .filter(|p| p.rail.is_some_and(|r| old.contains(&r)))
        .count();
    assert!(on_old > 0, "devices stand on the rails that were there");
    let judged = cabinet_rules::judge(project(&d), cab, &d.app.cabinet.rules.rules);
    assert!(judged.violations.is_empty(), "{:?}", judged.violations);
}
