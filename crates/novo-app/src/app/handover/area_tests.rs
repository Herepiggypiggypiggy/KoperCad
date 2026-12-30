//! Handover package: refuses an empty project, then writes the numbered
//! files, names what it left out, and replaces its own files on a second run.

use novo_core::{DeviceTag, Value};

use crate::actions::Action;
use crate::app::Level;
use crate::app::gate1_tests::Drive;

#[test]
fn the_package_fills_one_folder_and_says_what_it_left_out() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let file = dir.path().join("Plant.novo");
    assert!(d.app.save_to(&file));
    d.frame();

    let folder = dir.path().join("Plant handover");
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Parts", |tx| {
            let part = tx.add_part("ACME", "C1")?;
            tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
            let device = tx.add_device(DeviceTag::parse("=A1+CAB1-K1").unwrap(), "")?;
            tx.assign_part(device, part)?;
            Ok(())
        })
        .unwrap();
    d.frame();
    let first_page = d
        .app
        .backend
        .document()
        .unwrap()
        .project()
        .pages_in_order()
        .first()
        .map(|p| p.name.to_string())
        .unwrap();
    d.app.settings.plot_sets.insert(
        crate::app::pdf::owner_tag(&file),
        vec![crate::settings::PlotSetChoice {
            name: "Issue A3".into(),
            pages: vec![first_page],
            ..Default::default()
        }],
    );

    assert_eq!(
        d.app.export_handover_to(&folder).as_deref(),
        Some(folder.as_path())
    );
    for name in [
        "0 Contents.pdf",
        "1 Drawing set.pdf",
        "2 Revisions.pdf",
        "3 Parts list.pdf",
        "9 Lists.xlsx",
        "1 Plot set Issue A3.pdf",
    ] {
        assert!(folder.join(name).exists(), "{name}");
    }
    // Nothing wired, no strips, no cables, no safety function, no commissioning.
    for name in [
        "4 Wire list.pdf",
        "5 Terminal plan.pdf",
        "6 Cable schedule.pdf",
        "7 Commissioning record.pdf",
        "8 Safety functions.pdf",
    ] {
        assert!(!folder.join(name).exists(), "{name}");
    }
    assert!(!folder.join("11 Assembly documents.pdf").exists());
    assert!(!folder.join("12 Safety documentation.pdf").exists());
    // No plate and no wires: no workshop pack.
    assert!(!folder.join("Workshop").exists());
    let last = &d.app.messages().last().unwrap().text;
    assert!(
        last.contains("Left out") && last.contains("4 Wire list.pdf"),
        "{last}"
    );
    assert!(last.contains("no assembly data entered"), "{last}");

    // The contents page carries the exact-or-estimate table.
    let bytes = std::fs::read(folder.join("0 Contents.pdf")).unwrap();
    let pdf = lopdf::Document::load_mem(&bytes).unwrap();
    let pages: Vec<u32> = pdf.get_pages().keys().copied().collect();
    let text = pdf.extract_text(&pages).unwrap();
    assert!(text.contains("exact or estimated"), "{text}");
    assert!(text.contains("Left out"), "{text}");
    assert!(
        !text.to_lowercase().contains("left out: left out"),
        "the reason is not prefixed twice: {text}"
    );

    // An old file this run no longer writes is removed, the user's own file stays.
    std::fs::write(folder.join("8 Safety functions.pdf"), b"old").unwrap();
    std::fs::write(folder.join("Customer notes.pdf"), b"theirs").unwrap();
    std::fs::create_dir_all(folder.join("Workshop")).unwrap();
    // A second run replaces its own files.
    assert!(d.app.export_handover_to(&folder).is_some());
    let said = d
        .app
        .messages
        .last()
        .expect("the handover says where it went");
    assert!(said.stays, "PC2-97: the toast waits for a click");
    assert_eq!(d.app.messages().last().unwrap().level, Level::Info);
    assert!(
        !folder.join("8 Safety functions.pdf").exists(),
        "stale file removed"
    );
    assert!(folder.join("Customer notes.pdf").exists());
    let bytes = std::fs::read(folder.join("0 Contents.pdf")).unwrap();
    let pdf = lopdf::Document::load_mem(&bytes).unwrap();
    let pages: Vec<u32> = pdf.get_pages().keys().copied().collect();
    let text = pdf.extract_text(&pages).unwrap();
    assert!(text.contains("earlier package is still here"), "{text}");
    let last = &d.app.messages().last().unwrap().text;
    assert!(
        last.contains("replaced") && last.contains("removed"),
        "{last}"
    );
}

#[test]
fn open_problems_are_asked_about_before_anything_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    // The shipped starter is clean; this one has its cabinet door warning.
    d.app.open_tight_door_example();
    d.frame();
    let summary = novo_checks::Summary::of(d.app.problems());
    assert!(
        summary.errors + summary.warnings > 0,
        "the example carries a warning"
    );
    d.app.ask_handover();
    assert!(
        d.app.wb.revisions.handover.is_some(),
        "asked, nothing written yet"
    );
    assert!(d.app.wb.exports.last.is_none());
}

#[test]
fn the_question_lists_errors_first_and_a_row_jumps_to_its_page() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    // A lone contactor: its pins are open, so the checks warn about a symbol
    // that is drawn on the page.
    let symbol = d.place("contactor", 100.0, 100.0);
    d.frame();
    d.app.ask_handover();
    let ask = d.app.wb.revisions.handover.as_ref().expect("asked");
    assert!(!ask.lines.is_empty());
    let first_warning = ask.lines.iter().position(|l| !l.error);
    let last_error = ask.lines.iter().rposition(|l| l.error);
    if let (Some(w), Some(e)) = (first_warning, last_error) {
        assert!(e < w, "errors come before warnings");
    }
    let place = ask.lines.iter().find_map(|l| l.place).unwrap_or_else(|| {
        let all: Vec<_> = ask.lines.iter().map(|l| l.message.clone()).collect();
        panic!("no problem is drawn: {all:?}")
    });
    assert_eq!(place.symbol, Some(symbol));
    // A frame with the question open must not write anything or lose it.
    d.frame();
    assert!(d.app.wb.revisions.handover.is_some());
    assert!(d.app.wb.exports.last.is_none());
    d.app.jump(place, true);
    d.frame();
    assert_eq!(d.app.current_page, Some(place.page));
}

#[test]
fn a_problem_that_is_not_drawn_has_no_place_to_jump_to() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    // The shipped starter is clean; this one has its cabinet door warning.
    d.app.open_tight_door_example();
    d.frame();
    d.app.ask_handover();
    let ask = d.app.wb.revisions.handover.as_ref().expect("asked");
    // The example's one warning is the cabinet door: it is on no page, so
    // its row offers the Issues list instead of a jump.
    assert!(ask.lines.iter().all(|l| l.place.is_none()));
}

#[test]
fn a_package_handed_over_with_open_problems_says_so_in_its_notes() {
    use super::open_problems_note;
    let s = |errors, warnings| novo_checks::Summary {
        not_checked: 0,
        errors,
        warnings,
        infos: 3,
    };
    assert_eq!(open_problems_note(&s(0, 0)), None);
    let note = open_problems_note(&s(1, 2)).unwrap();
    assert!(note.contains("1 error · 2 warnings"), "{note}");
    assert!(note.starts_with("Handed over with open problems"));
}

#[test]
fn assembly_data_adds_the_assembly_documents_to_the_package() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let file = dir.path().join("Plant.novo");
    assert!(d.app.save_to(&file));
    d.frame();
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Assembly", |tx| {
            let part = tx.add_part("ACME", "C1")?;
            let device = tx.add_device(DeviceTag::parse("=A1+CAB1-K1").unwrap(), "")?;
            tx.assign_part(device, part)?;
            tx.set_info(|i| {
                i.properties.insert("assembly.un".into(), "400".into());
            })?;
            Ok(())
        })
        .unwrap();
    d.frame();
    let folder = dir.path().join("Plant handover");
    assert!(d.app.export_handover_to(&folder).is_some());
    let sheet = folder.join("11 Assembly documents.pdf");
    assert!(sheet.exists());
    assert!(std::fs::read(&sheet).unwrap().starts_with(b"%PDF"), "a PDF");
    let bytes = std::fs::read(folder.join("0 Contents.pdf")).unwrap();
    let pdf = lopdf::Document::load_mem(&bytes).unwrap();
    let pages: Vec<u32> = pdf.get_pages().keys().copied().collect();
    let text = pdf.extract_text(&pages).unwrap();
    assert!(text.contains("11 Assembly documents.pdf"), "{text}");
}

#[test]
fn a_safety_function_adds_the_safety_documentation_to_the_package() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let file = dir.path().join("Plant.novo");
    assert!(d.app.save_to(&file));
    d.frame();
    let list = vec![novo_checks::safety::SafetyFunction::new("Door")];
    assert!(d.app.store_safety_functions(&list));
    d.frame();
    let folder = dir.path().join("Plant handover");
    assert!(d.app.export_handover_to(&folder).is_some());
    let sheet = folder.join("12 Safety documentation.pdf");
    assert!(sheet.exists());
    assert!(std::fs::read(&sheet).unwrap().starts_with(b"%PDF"), "a PDF");
}

#[test]
fn the_safety_documentation_prints_in_the_project_language() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let file = dir.path().join("Plant.novo");
    assert!(d.app.save_to(&file));
    d.frame();
    use novo_checks::safety::{Block, Role, SafetyFunction};
    use novo_checks::{risk, safety_spec::Spec, validation};
    let mut door = SafetyFunction::new("Front guard");
    door.blocks = vec![
        Block::new(Role::Sensor, "Guard switch"),
        Block::new(Role::Logic, "Safety relay"),
        Block::new(Role::Actuator, "Contactors"),
    ];
    door.severity = "S2".into();
    door.frequency = "F1".into();
    door.avoidance = "P2".into();
    for (b, v) in door.blocks.iter_mut().zip([2_000_000.0, 60.0, 1_000_000.0]) {
        if b.role == Role::Logic {
            b.channel1[0].basis = novo_checks::safety::Basis::Mttfd;
        }
        b.channel1[0].value = Some(v);
        b.channel2 = b.channel1.clone();
    }
    door.stop_category = Some(0);
    door.spec = Some(Spec {
        hazard: "Crushing by the press ram".into(),
        trigger: "The front guard opens".into(),
        inputs: vec!["Guard switch".into()],
        outputs: vec!["Contactors".into()],
        reaction: "The press drive is switched off".into(),
        fault_reaction: "A discrepancy blocks the restart".into(),
        required_pl: "d".into(),
        stop_category: Some(0),
        response_ms: Some(150.0),
        stop_time_s: Some(1.5),
        reset: "manual".into(),
        modes: vec!["automatic".into()],
        ..Spec::default()
    });
    let mut hazard = risk::Hazard::new("H1", "Crushing at the press ram");
    hazard.phase = "Operation".into();
    hazard.task = "Loading".into();
    hazard.measures = vec![
        risk::Measure {
            kind: risk::MeasureKind::Safeguard,
            text: "Interlocked front guard".into(),
        },
        risk::Measure {
            kind: risk::MeasureKind::Information,
            text: "Warning sign at the ram".into(),
        },
    ];
    hazard.after = risk::Rating4 {
        severity: 3,
        exposure: 1,
        occurrence: 1,
        avoidance: 1,
    };
    hazard.function = Some("Front guard".into());
    let assessment = risk::RiskAssessment {
        use_limits: "Forming sheet steel by one trained operator".into(),
        space_limits: "Press cell of 3 x 4 m".into(),
        time_limits: "20 years, proof test every 12 months".into(),
        hazards: vec![hazard],
    };
    let first = validation::plan(d.app.backend.document().unwrap().project(), &door)
        .first()
        .map(|c| c.id.clone())
        .unwrap();
    let records = vec![validation::Validation {
        function: "Front guard".into(),
        start: None,
        records: vec![validation::Record {
            id: first,
            outcome: validation::Outcome::Pass,
            by: "J. Jansen".into(),
            date: "2026-12-10".into(),
            measured: "112 ms".into(),
            note: "Press stopped".into(),
            basis: validation::fingerprint(&door),
        }],
    }];
    // A second function with a thin, partly wrong specification: its findings print too.
    let mut rear = SafetyFunction::new("Rear guard");
    rear.stop_category = Some(1);
    rear.stop_delay_s = Some(2.5);
    rear.spec = Some(Spec {
        trigger: "The rear guard opens".into(),
        required_pl: "z".into(),
        stop_category: Some(3),
        stop_time_s: Some(1.5),
        reset: "auto".into(),
        modes: vec!["night".into()],
        ..Spec::default()
    });
    assert!(d.app.store_safety_functions(&[door, rear]));
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Language", |tx| {
            tx.set_info(|i| {
                i.properties.insert(
                    novo_reports::i18n::LANGUAGE_KEY.into(),
                    novo_core::Value::Text("nl".into()),
                );
                if let Some(v) = risk::encode(&assessment) {
                    i.properties.insert(risk::RISK_KEY.into(), v);
                }
                if let Some(v) = validation::encode(&records) {
                    i.properties.insert(validation::VALIDATION_KEY.into(), v);
                }
            })
        })
        .unwrap();
    d.frame();
    let out = dir.path().join("pack.pdf");
    assert!(d.app.write_safety_doc(&out).is_some());
    let pdf = lopdf::Document::load_mem(&std::fs::read(&out).unwrap()).unwrap();
    let pages: Vec<u32> = pdf.get_pages().keys().copied().collect();
    let text = pdf.extract_text(&pages).unwrap();
    assert!(text.contains("Geen certificering"), "{text}");
    assert!(text.contains("Overzicht berekening"), "{text}");
    assert!(text.contains("Crushing at the press ram"), "{text}");
    assert!(text.contains("112 ms"), "{text}");
    // A hand-run sample for the evidence folder.
    if let Some(keep) = std::env::var_os("KOPERCAD_SAMPLE_DIR") {
        std::fs::copy(
            &out,
            std::path::Path::new(&keep).join("safety documentation nl.pdf"),
        )
        .unwrap();
    }
}
