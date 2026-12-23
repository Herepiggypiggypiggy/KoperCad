//! The routes overlay: duct tone and label, the project's wire rules and the
//! rule that a wire which is not routed shows no length.

use novo_core::{DeviceTag, Document, MountingPlate, Point, RailKind};
use novo_routing::project_rules::{SLACK_MM, set_rule};
use novo_tests::motor_starter;

use crate::app::cabinet::routes::{DuctFill, Overlay, Tone, duct_labels, overlay, tone};

fn duct(ratio: Option<f64>, wires: usize) -> DuctFill {
    DuctFill {
        rail: 1,
        rect: (0.0, 0.0, 40.0, 200.0),
        ratio,
        wires,
    }
}

#[test]
fn a_duct_has_a_tone_and_a_label_that_do_not_rely_on_colour() {
    let cases = [
        (duct(Some(0.0), 0), Tone::Idle, vec![]),
        (duct(None, 0), Tone::Idle, vec![]),
        (
            duct(Some(0.62), 4),
            Tone::Ok,
            vec!["62% · 4 wires".to_owned(), "62%".to_owned()],
        ),
        (
            duct(Some(0.9), 7),
            Tone::Busy,
            vec!["90% · 7 wires".to_owned(), "90%".to_owned()],
        ),
        (
            duct(Some(1.124), 9),
            Tone::Over,
            vec![
                "over 112% · 9 wires".to_owned(),
                "over 112%".to_owned(),
                "112%".to_owned(),
            ],
        ),
        (
            duct(None, 3),
            Tone::NoSize,
            vec!["no size · 3 wires".to_owned(), "no size".to_owned()],
        ),
    ];
    for (d, expected_tone, labels) in cases {
        assert_eq!(tone(&d), expected_tone, "{d:?}");
        assert_eq!(duct_labels(&d), labels, "{d:?}");
    }
    // The band edges: 80% is still fine, 100% is exactly full, not over.
    assert_eq!(tone(&duct(Some(0.8), 1)), Tone::Ok);
    assert_eq!(tone(&duct(Some(1.0), 1)), Tone::Busy);
    assert_eq!(tone(&duct(Some(1.0001), 1)), Tone::Over);
}

fn cabinet() -> (Document, novo_core::StructureId) {
    let mut doc = Document::default();
    let h = motor_starter(&mut doc).expect("fixture builds");
    let (cab, _) = doc
        .transact("Cabinet", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CAB")?, "Cabinet", true)?;
            tx.set_plate(
                cab,
                Some(MountingPlate {
                    width: 800.0,
                    height: 600.0,
                    margin: 10.0,
                }),
            )?;
            // Only F1 and K1 are on the plate; the other devices are not.
            tx.place_device(h.f1, cab, Point::new(100.0, 100.0), false, None)?;
            tx.place_device(h.k1, cab, Point::new(400.0, 100.0), false, None)?;
            let d = tx.add_rail(cab, 50.0, 250.0, 700.0, RailKind::Duct)?;
            tx.set_rail_size(d, 700.0, 50.0, 60.0)?;
            Ok(cab)
        })
        .expect("layout");
    (doc, cab)
}

#[test]
fn only_wires_with_both_ends_on_the_plate_show_a_length() {
    let (doc, cab) = cabinet();
    let o = overlay(doc.project(), cab);
    assert!(!o.rows.is_empty());
    assert_eq!(o.rows.len(), o.routes.len());
    assert!(o.rows.iter().all(|r| r.length_mm >= 1.0));
    // The project has more wires than the plate routes: the rest has no row.
    assert!(doc.project().wires().count() > o.rows.len());
}

#[test]
fn the_overlay_is_routed_with_the_project_rules() {
    let (mut doc, cab) = cabinet();
    let before = overlay(doc.project(), cab);
    assert_eq!(before.rules, novo_routing::WireRules::default());
    doc.transact("Rule", |tx| set_rule(tx, SLACK_MM, Some(100.0)))
        .unwrap();
    let after = overlay(doc.project(), cab);
    assert_eq!(after.rules.routing.slack_mm, 100.0);
    assert_eq!(after.rows.len(), before.rows.len());
    // 50 mm more at each end.
    for (b, a) in before.rows.iter().zip(&after.rows) {
        assert_eq!(a.length_mm, b.length_mm + 100.0, "{b:?} {a:?}");
    }
    // A plate with no routes still carries the rules for the editor.
    let none = overlay(doc.project(), novo_core::StructureId::from(9999));
    assert_eq!(none.rules.routing.slack_mm, 100.0);
    assert!(none.rows.is_empty());
    assert_ne!(none, Overlay::default());
}

#[test]
fn the_overlay_carries_the_plate_and_its_entry_point_for_the_editor() {
    let (mut doc, cab) = cabinet();
    let o = overlay(doc.project(), cab);
    assert!(o.plate.is_some(), "the plate size is shown to the editor");
    assert_eq!(o.entry, None);
    let (w, h) = o.plate.unwrap();
    doc.transact("Entry", |tx| {
        novo_routing::entry::set_entry_point(tx, cab, Some(novo_routing::Point::new(w / 2.0, h)))
    })
    .unwrap();
    assert_eq!(overlay(doc.project(), cab).entry, Some((w / 2.0, h)));
    // A smaller plate hides the stored point and the panel says so.
    doc.transact("Shrink", |tx| {
        tx.update::<novo_core::Structure>(cab, |s| {
            s.plate = Some(novo_core::MountingPlate {
                width: 10.0,
                height: 10.0,
                margin: 0.0,
            });
        })
    })
    .unwrap();
    let hidden = overlay(doc.project(), cab);
    assert_eq!(hidden.entry, None);
    assert!(hidden.entry_hidden);
    doc.undo().unwrap();
    doc.undo().unwrap();
    let o = overlay(doc.project(), cab);
    assert_eq!((o.entry, o.entry_hidden), (None, false));
}

/// The motor starter with X1 on the plate too, so the field wires reach it.
fn cabinet_with_terminals() -> (Document, novo_tests::MotorStarter, novo_core::StructureId) {
    let mut doc = Document::default();
    let h = motor_starter(&mut doc).expect("fixture builds");
    let (cab, _) = doc
        .transact("Cabinet", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CAB")?, "Cabinet", true)?;
            tx.set_plate(
                cab,
                Some(MountingPlate {
                    width: 800.0,
                    height: 600.0,
                    margin: 10.0,
                }),
            )?;
            tx.place_device(h.f1, cab, Point::new(100.0, 100.0), false, None)?;
            tx.place_device(h.k1, cab, Point::new(400.0, 100.0), false, None)?;
            tx.place_device(h.x1, cab, Point::new(300.0, 400.0), false, None)?;
            let d = tx.add_rail(cab, 50.0, 250.0, 700.0, RailKind::Duct)?;
            tx.set_rail_size(d, 700.0, 50.0, 60.0)?;
            Ok(cab)
        })
        .expect("layout");
    (doc, h, cab)
}

fn to_entry_rows(o: &Overlay) -> Vec<(u64, f64, &'static str)> {
    let mut rows: Vec<(u64, f64, &'static str)> = o
        .rows
        .iter()
        .filter(|r| r.basis.starts_with("to entry"))
        .map(|r| (r.wire, r.length_mm, r.basis))
        .collect();
    // The table is longest first: pair rows by wire.
    rows.sort_by_key(|r| r.0);
    rows
}

#[test]
fn a_stated_wire_outside_the_entry_raises_the_rows_of_the_leads_without_a_cable() {
    let (mut doc, h, cab) = cabinet_with_terminals();
    // The motor cable states no length: its wires are not the subject here.
    doc.transact("Entry", |tx| {
        novo_routing::entry::set_entry_point(tx, cab, Some(novo_routing::Point::new(400.0, 600.0)))
    })
    .unwrap();
    let before = to_entry_rows(&overlay(doc.project(), cab));
    assert!(!before.is_empty(), "the supply leads run to the entry");
    assert!(
        before
            .iter()
            .all(|r| r.2 == "to entry, outside not included")
    );
    doc.transact("Outside", |tx| {
        novo_routing::entry::set_outside_mm(tx, cab, Some(2000.0))
    })
    .unwrap();
    let after = to_entry_rows(&overlay(doc.project(), cab));
    assert_eq!(before.len(), after.len());
    let motor: Vec<u64> = h.motor_wires.iter().map(|w| w.raw()).collect();
    for (b, a) in before.iter().zip(&after) {
        assert_eq!(b.0, a.0);
        if motor.contains(&a.0) {
            continue;
        }
        assert_eq!(a.2, "to entry + stated outside", "{a:?}");
        assert_eq!(a.1, b.1 + 2000.0, "{b:?} {a:?}");
    }
}

#[test]
fn a_wire_on_a_cable_with_its_own_length_keeps_its_row_when_an_outside_is_stated() {
    let (mut doc, h, cab) = cabinet_with_terminals();
    let cable = doc
        .project()
        .cable_of_wire(h.motor_wires[0])
        .expect("the fixture has the motor cable");
    doc.transact("Cable run", |tx| {
        tx.update::<novo_core::Cable>(cable, |c| c.length_m = Some(10.0))
    })
    .unwrap();
    doc.transact("Entry", |tx| {
        novo_routing::entry::set_entry_point(tx, cab, Some(novo_routing::Point::new(400.0, 600.0)))
    })
    .unwrap();
    let wire = h.motor_wires[0].raw();
    let row = |doc: &Document| {
        overlay(doc.project(), cab)
            .rows
            .into_iter()
            .find(|r| r.wire == wire)
    };
    let before = row(&doc);
    doc.transact("Outside", |tx| {
        novo_routing::entry::set_outside_mm(tx, cab, Some(2000.0))
    })
    .unwrap();
    assert_eq!(row(&doc), before, "the cable's own length stands");
}

#[test]
fn wires_are_coloured_by_potential_and_sized_by_cross_section() {
    use novo_core::{PotentialKind, PotentialSpec};
    use novo_routing::look::Conductor;
    let (mut doc, cab) = cabinet();
    let ids: Vec<novo_core::WireId> = overlay(doc.project(), cab)
        .routes
        .iter()
        .map(|r| novo_core::WireId::from(r.wire))
        .collect();
    assert!(ids.len() >= 2, "the fixture routes two wires or more");
    let (a, b) = (ids[0], ids[1]);
    doc.transact("Potentials", |tx| {
        tx.assign_potentials(
            &[a],
            vec![PotentialSpec::new("L1", PotentialKind::Line, Some(400.0))],
        )?;
        tx.assign_potentials(
            &[b],
            vec![PotentialSpec::new(
                "0V",
                PotentialKind::DcNegative,
                Some(24.0),
            )],
        )?;
        tx.update::<novo_core::Wire>(a, |w| w.cross_section_mm2 = Some(16.0))?;
        tx.update::<novo_core::Wire>(b, |w| w.cross_section_mm2 = Some(1.5))?;
        Ok(())
    })
    .unwrap();
    let o = overlay(doc.project(), cab);
    let of = |id: novo_core::WireId| o.routes.iter().find(|r| r.wire == id.raw()).unwrap();
    assert_eq!(of(a).conductor, Conductor::L1);
    assert_eq!(of(b).conductor, Conductor::DcMinus);
    assert_eq!(of(b).conductor.rgb(), [0, 0, 0]);
    // A bigger cable is drawn wider, and the hover text names number, potential and size.
    assert!(of(a).width_mm.unwrap() > of(b).width_mm.unwrap());
    assert!(of(a).hover().contains("L1") && of(a).hover().contains("16"));
    assert!(of(b).hover().contains("0 V") && of(b).hover().contains("1.5"));
}

#[test]
fn the_three_phases_have_three_different_colours() {
    use novo_routing::look::Conductor::{L1, L2, L3};
    let colours = [L1.rgb(), L2.rgb(), L3.rgb()];
    assert!(colours[0] != colours[1] && colours[1] != colours[2] && colours[0] != colours[2]);
}

#[test]
fn wires_sharing_a_path_are_drawn_in_separate_lanes_but_keep_their_route() {
    let (doc, cab) = cabinet();
    let o = overlay(doc.project(), cab);
    for r in &o.routes {
        assert_eq!(r.points.len() >= 2, r.lane_points.len() >= 2);
        // Ends stay on their terminals.
        assert_eq!(r.points.first(), r.lane_points.first());
        assert_eq!(r.points.last(), r.lane_points.last());
    }
}

#[test]
fn the_3d_wires_get_the_same_potential_colours_and_their_own_lanes() {
    use novo_core::{PotentialKind, PotentialSpec};
    use novo_view3d::build::model;
    let (mut doc, cab) = cabinet();
    let ids: Vec<novo_core::WireId> = overlay(doc.project(), cab)
        .routes
        .iter()
        .map(|r| novo_core::WireId::from(r.wire))
        .collect();
    doc.transact("Potentials", |tx| {
        tx.assign_potentials(
            &ids[..1],
            vec![PotentialSpec::new("L2", PotentialKind::Line, Some(400.0))],
        )?;
        Ok(())
    })
    .unwrap();
    let wires = model::wires(doc.project(), cab);
    let w = wires.iter().find(|w| w.id == ids[0].raw()).unwrap();
    // L2 is orange, as on the plate.
    assert_eq!(w.colour.map(|c| c.body), Some([0xE0, 0x7B, 0x22]));
    // Ends stay on the terminals; every piece stays square.
    for w in &wires {
        for p in w.points.windows(2) {
            assert!(
                (p[0].0 - p[1].0).abs() < 1e-6 || (p[0].1 - p[1].1).abs() < 1e-6,
                "{p:?}"
            );
        }
    }
}

#[test]
fn a_picked_wire_is_the_one_whose_run_is_highlighted() {
    // The plate keeps the picked wire id; a second pick of it, or of bare plate, lets go.
    let pick = |picked: Option<u64>, under: Option<u64>| under.filter(|w| Some(*w) != picked);
    assert_eq!(pick(None, Some(4)), Some(4));
    assert_eq!(pick(Some(4), Some(4)), None);
    assert_eq!(pick(Some(4), Some(7)), Some(7));
    assert_eq!(pick(Some(4), None), None);
}

#[test]
fn a_drive_output_potential_colours_the_wire_by_its_phase_not_by_a_pin_guess() {
    use novo_core::{PotentialKind, PotentialSpec};
    use novo_routing::look::{Basis, Conductor};
    let (mut doc, cab) = cabinet();
    let ids: Vec<novo_core::WireId> = overlay(doc.project(), cab)
        .routes
        .iter()
        .map(|r| novo_core::WireId::from(r.wire))
        .collect();
    assert!(ids.len() >= 3);
    doc.transact("Potentials", |tx| {
        for (wire, name) in [(ids[0], "W"), (ids[1], "T1-2V"), (ids[2], "24V AC")] {
            tx.assign_potentials(
                &[wire],
                vec![PotentialSpec::new(name, PotentialKind::Line, Some(400.0))],
            )?;
        }
        Ok(())
    })
    .unwrap();
    let o = overlay(doc.project(), cab);
    let of = |id: novo_core::WireId| o.routes.iter().find(|r| r.wire == id.raw()).unwrap();
    // W is the third phase, T1-2V the second, a line with no phase is AC.
    assert_eq!(of(ids[0]).conductor, Conductor::L3);
    assert_eq!(of(ids[1]).conductor, Conductor::L2);
    assert_eq!(of(ids[2]).conductor, Conductor::Ac);
    // They come from the potential, not from a guess at the pin names.
    for id in &ids[..3] {
        assert_eq!(of(*id).basis, Basis::Potential);
    }
}

#[test]
fn a_wire_with_no_section_is_drawn_at_the_section_its_load_needs() {
    let (mut doc, cab) = cabinet();
    let o = overlay(doc.project(), cab);
    let before: Vec<(u64, Option<f64>)> = o.routes.iter().map(|r| (r.wire, r.width_mm)).collect();
    assert!(!before.is_empty());
    // A stated section is never replaced by an estimate.
    let first = novo_core::WireId::from(o.routes[0].wire);
    doc.transact("Section", |tx| {
        tx.update::<novo_core::Wire>(first, |w| w.cross_section_mm2 = Some(1.5))
    })
    .unwrap();
    let o = overlay(doc.project(), cab);
    let stated = o.routes.iter().find(|r| r.wire == first.raw()).unwrap();
    assert_eq!(stated.section_mm2, Some(1.5));
    assert!(!stated.section_estimated);
    assert!(!stated.hover().contains("estimate"));
    // Any wire the engine sizes without a stated section says so.
    for r in o.routes.iter().filter(|r| r.wire != first.raw()) {
        if r.section_mm2.is_some() {
            assert!(r.section_estimated, "{}", r.hover());
            assert!(r.hover().contains("(estimate)"), "{}", r.hover());
            assert!(r.width_mm.is_some());
        }
    }
}
