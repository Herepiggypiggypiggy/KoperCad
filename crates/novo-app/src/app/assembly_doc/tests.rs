//! The Assembly (IEC 61439) window: opens from the Check command, draws
//! every tab on the starter example, keeps records in the project and
//! exports the sheet.

use novo_checks::assembly::store;
use novo_core::Value;

use crate::actions::Action;
use crate::app::gate1_tests::Drive;

fn drive() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    (dir, d)
}

fn open(d: &mut Drive) {
    d.app.wb.queued.push("check.assembly");
    d.frame();
    d.frame();
}

#[test]
fn opens_and_draws_every_tab() {
    let (_dir, mut d) = drive();
    assert!(d.app.wb.engineering.assembly_doc.is_none());
    open(&mut d);
    assert!(d.app.wb.engineering.assembly_doc.is_some());
    for tab in 0..4 {
        d.app.wb.engineering.assembly_doc.as_mut().unwrap().tab = tab;
        d.frame();
        d.frame();
    }
    // The same command closes it.
    d.app.wb.queued.push("check.assembly");
    d.frame();
    assert!(d.app.wb.engineering.assembly_doc.is_none());
}

#[test]
fn a_record_in_the_project_shows_in_the_design_tab_and_exports() {
    let (dir, mut d) = drive();
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("record", |tx| {
            tx.set_info(|i| {
                i.properties.insert(
                    "assembly.design.protection".into(),
                    Value::Text("test|A. Tester|2026-12-07|IP report 3|pass||".into()),
                );
                i.properties
                    .insert("assembly.maker".into(), Value::Text("KoperVonk".into()));
            })
        })
        .unwrap();
    assert!(store::read_design(d.doc().project(), "protection").is_some());
    open(&mut d);
    d.app.wb.engineering.assembly_doc.as_mut().unwrap().tab = 1;
    d.frame();
    let out = dir.path().join("assembly.pdf");
    let written = d.app.write_assembly_doc(&out, "0001").expect("exported");
    let bytes = std::fs::read(written).unwrap();
    assert!(bytes.starts_with(b"%PDF"), "not a PDF");
    assert!(bytes.len() > 1500);
}

// ---- the stored heat result goes stale with every input of the calculation ----

mod stale {
    use super::*;
    use crate::app::calculations::CalcWindow;
    use crate::app::calculations::assembly_heat::{self as heat, AssemblyForm};
    use novo_checks::assembly::heat as stored;
    use novo_core::{Device, StructureId};
    use novo_thermal::assembly::Grouping;

    /// A project with a kept heat result computed with bars and wiring typed
    /// (so their numbers matter), the Calculations window open on that form.
    fn kept() -> (tempfile::TempDir, Drive) {
        let (dir, mut d) = drive();
        let mut win = CalcWindow::default();
        {
            let f = win.assembly_form_mut();
            f.with_bars = true;
            f.with_wires = true;
        }
        d.app.wb.engineering.calculations = Some(win);
        d.app.keep_heat_result();
        assert!(
            stored::read(d.doc().project()).is_some(),
            "a result is kept"
        );
        assert!(!is_stale(&d), "fresh result is not stale");
        (dir, d)
    }

    fn is_stale(d: &Drive) -> bool {
        let project = d.doc().project();
        let now = super::super::heat_now(d.app.wb.engineering.calculations.as_ref(), project);
        stored::read(project).unwrap().stale(now.as_deref())
    }

    fn form_change(name: &str, change: impl FnOnce(&mut AssemblyForm)) {
        let (_dir, mut d) = kept();
        change(
            d.app
                .wb
                .engineering
                .calculations
                .as_mut()
                .unwrap()
                .assembly_form_mut(),
        );
        assert!(is_stale(&d), "changing {name} makes the result stale");
    }

    fn placed(d: &Drive) -> (StructureId, u64) {
        let project = d.doc().project();
        let enc = heat::enclosures(project)[0].0;
        let id = novo_layout::model::load(project, enc).unwrap().placements[0].id;
        (enc, id)
    }

    #[test]
    fn every_form_input_matters() {
        form_change("ambient", |f| f.ambient_c += 5.0);
        form_change("diversity", |f| f.diversity = 0.7);
        form_change("top factor", |f| f.top_factor += 0.1);
        form_change("assembly rating", |f| f.rated_a = 63.0);
        form_change("touched surface", |f| f.touched = true);
        form_change("installation", |f| f.installation = 2);
        for i in 0..4 {
            form_change("a statement", move |f| f.stated[i] = true);
        }
        form_change("bar width", |f| f.bar_width_mm += 10.0);
        form_change("bar thickness", |f| f.bar_thickness_mm += 1.0);
        form_change("bar length", |f| f.bar_length_m += 0.5);
        form_change("bar current", |f| f.bar_current_a += 50.0);
        form_change("bar count", |f| f.bar_count += 1.0);
        form_change("bar k3", |f| f.bar_k3 = 0.9);
        form_change("bar table current", |f| f.bar_table_a = 500.0);
        form_change("bar orientation", |f| f.bar_derate = true);
        form_change("wire length", |f| f.wire_length_m += 5.0);
        form_change("wire section", |f| f.wire_section_mm2 = 4.0);
        form_change("wire current", |f| f.wire_current_a += 2.0);
        form_change("wire count", |f| f.wire_count += 1.0);
        form_change("wire 30 degree current", |f| f.wire_i30_a = 30.0);
        form_change("wire grouping", |f| f.wire_grouping = Grouping::Spaced);
        form_change("bars removed", |f| f.with_bars = false);
        form_change("wires removed", |f| f.with_wires = false);
    }

    #[test]
    fn the_enclosure_size_matters() {
        let (_dir, mut d) = kept();
        let (enc, _) = placed(&d);
        let mut e = novo_layout::model::enclosure_of(d.doc().project(), enc).unwrap();
        e.width += 100.0;
        d.app
            .backend
            .document_mut()
            .unwrap()
            .transact("wider", |tx| novo_layout::model::set_enclosure(tx, enc, &e))
            .unwrap();
        assert!(is_stale(&d));
    }

    #[test]
    fn a_device_loss_or_load_matters() {
        for (name, key, value) in [
            ("device loss", "power_loss_w", 123.0),
            ("device load factor", "load_factor", 0.4),
        ] {
            let (_dir, mut d) = kept();
            let (_, id) = placed(&d);
            d.app
                .backend
                .document_mut()
                .unwrap()
                .transact(name, |tx| {
                    tx.update::<Device>(novo_core::DeviceId::from(id), |dev| {
                        dev.properties.insert(key.into(), Value::Float(value));
                    })
                })
                .unwrap();
            assert!(is_stale(&d), "{name}");
        }
    }

    #[test]
    fn a_result_without_an_enclosure_to_compute_for_is_stale() {
        let (_dir, mut d) = kept();
        // Nothing can be built for a missing enclosure: stale, not a pass.
        let project = d.doc().project();
        let h = stored::read(project).unwrap();
        assert!(h.stale(None));
        d.app.wb.engineering.calculations = None;
        // Closed window: the form kept with the result is compared, so the
        // unchanged project is still fresh.
        assert!(!is_stale(&d));
    }

    #[test]
    fn the_kept_form_survives_the_text_round_trip() {
        let f = AssemblyForm {
            ambient_c: 41.5,
            stated: [true, false, true, false, true],
            with_bars: true,
            project_wires: false,
            incoming_a: 160.0,
            busbar_group_a: 125.0,
            cap_loss_w: 90.0,
            cap_rise_k: 25.0,
            bar_derate: true,
            wire_grouping: Grouping::Touching,
            installation: 1,
            enclosure: Some(StructureId::from(7)),
            ..AssemblyForm::default()
        };
        assert_eq!(AssemblyForm::from_text(&f.to_text()), f);
    }

    #[test]
    fn text_kept_by_an_older_version_with_four_flags_still_loads() {
        let f = AssemblyForm::from_text("ambient=40;stated=1011;wires=0");
        assert_eq!(f.stated, [true, false, true, true, false]);
        assert_eq!(f.ambient_c, 40.0);
        // The partitions flag is the fifth character.
        let g = AssemblyForm::from_text("stated=00001");
        assert_eq!(g.stated, [false, false, false, false, true]);
    }
}

#[test]
fn the_sheet_exports_in_dutch_when_the_project_prints_dutch() {
    let (dir, mut d) = drive();
    // A study with as many fixed lines as possible: failing short-circuit and
    // dielectric ratings, a recorded design item, routine records of a unit.
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("study", |tx| {
            tx.set_info(|i| {
                for (k, v) in [
                    ("assembly.un", "400"),
                    ("assembly.ui", "300"),
                    ("assembly.icw", "4"),
                    ("assembly.maker", "KoperVonk"),
                    (
                        "assembly.design.protection",
                        "test|J. Jansen|2026-12-08|IP rapport 3|pass||",
                    ),
                    (
                        "assembly.routine.0001.dielectric",
                        "|J. Jansen|2026-12-08||pass|0.2 MΩ|",
                    ),
                    (
                        "assembly.routine.0001.function",
                        "|J. Jansen|2026-12-08||pass||",
                    ),
                    ("assembly.routine.0001.ip", "|J. Jansen|2026-12-08||fail||x"),
                ] {
                    i.properties.insert(k.into(), Value::Text(v.into()));
                }
            })
        })
        .unwrap();
    d.app.set_report_language("nl");
    let out = dir.path().join("assembly-nl.pdf");
    let written = d.app.write_assembly_doc(&out, "0001").expect("exported");
    assert!(std::fs::read(written).unwrap().starts_with(b"%PDF"));
    // Keep a copy for a person to read when asked (the test dir is removed).
    if let Ok(keep) = std::env::var("KOPERCAD_KEEP_ASSEMBLY_NL") {
        std::fs::copy(&out, keep).unwrap();
    }
}
