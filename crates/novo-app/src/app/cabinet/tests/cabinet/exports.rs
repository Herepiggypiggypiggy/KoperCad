//! Cabinet canvas tests: exports.

use super::*;

#[test]
fn plate_export_says_why_when_the_enclosure_has_no_plate() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_cabinet(&mut d);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    assert!(d.app.export_plate_pdf().is_none());
    let last = d.app.messages().last().unwrap();
    assert!(last.text.contains("no mounting plate"), "{}", last.text);
    assert!(crate::app::app_runs("export.plate"));
}

#[test]
fn plate_export_before_the_cabinet_was_opened_says_what_to_do() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    assert!(d.app.export_plate_pdf().is_none());
    let last = d.app.messages().last().unwrap();
    assert!(last.text.contains("Open the Cabinet"), "{}", last.text);
}

#[test]
fn plate_dxf_has_a_command_and_a_cabinet_button_and_writes_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    assert!(d.app.save_to(&dir.path().join("Plant.novo")));
    add_cabinet(&mut d);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    assert!(crate::app::app_runs("export.plate_dxf"));
    // No plate yet: says why, writes nothing.
    assert!(d.app.export_plate_dxf().is_none());
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    d.app.cabinet_ask(Ask::SetPlate(cab), Some(cab), None, &[]);
    // The Cabinet toolbar button asks the same thing as the command.
    d.app.cabinet_ask(Ask::ExportPlateDxf, Some(cab), None, &[]);
    let dxf: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "dxf"))
        .collect();
    assert!(
        !dxf.is_empty(),
        "a plate DXF is written next to the project"
    );
    let text = std::fs::read_to_string(&dxf[0]).unwrap();
    assert!(text.contains("SECTION"), "it is a DXF");
    let last = d.app.messages().last().unwrap();
    for file in &dxf {
        let name = file.file_name().unwrap().to_string_lossy();
        assert!(last.text.contains(&*name), "{name} not in {}", last.text);
    }
    // The command line (queued, as a menu row does) writes it again.
    d.app.wb.queued.push("export.plate_dxf");
    d.frame();
    let last = d.app.messages().last().unwrap();
    assert!(last.text.contains("plate"), "{}", last.text);
}

/// The hand drilling plan: says why when there is nothing to drill, and
/// writes the A4 PDF next to the project once a device with a hole pattern
/// stands on the plate. The Cabinet export menu asks the same as the command.
#[test]
fn the_drill_plan_is_exported_from_the_cabinet() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    assert!(d.app.save_to(&dir.path().join("Plant.novo")));
    add_cabinet(&mut d);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    assert!(crate::app::app_runs("export.drill_plan"));
    assert!(d.app.export_drill_plan_pdf().is_none(), "no plate yet");
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    d.app.cabinet_ask(Ask::SetPlate(cab), Some(cab), None, &[]);
    assert!(d.app.export_drill_plan_pdf().is_none(), "nothing to drill");
    let last = d.app.messages().last().unwrap();
    assert!(last.text.contains("Nothing to drill"), "{}", last.text);

    let part = project(&d).parts().next().unwrap().id;
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Holes", |tx| {
            tx.set_property(
                part,
                "hole_pattern",
                Some(Value::Text("4,4,4.2;41,86,4.2".into())),
            )
        })
        .unwrap();
    let device = novo_layout::model::candidates(project(&d), cab)[0].id;
    let l = layout_of(&d, cab);
    d.app
        .cabinet_ask(Ask::Drop(device, 100.0, 120.0), Some(cab), l, &[]);
    d.app
        .cabinet_ask(Ask::ExportDrillPlan, Some(cab), None, &[]);
    let pdf: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.to_string_lossy().ends_with("drill plan.pdf"))
        .collect();
    assert_eq!(pdf.len(), 1, "a drill plan is written next to the project");
    let bytes = std::fs::read(&pdf[0]).unwrap();
    assert!(bytes.starts_with(b"%PDF"));
}

/// One rule for every workshop file of a cabinet: exporting again replaces the
/// earlier file of the same project and cabinet (the message says "Replaced"),
/// whatever the format. A file the user changed or another program wrote
/// under that name is never replaced.
#[test]
fn exporting_a_plate_file_again_replaces_it_for_pdf_dxf_and_the_drill_plan() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    assert!(d.app.save_to(&dir.path().join("Plant.novo")));
    add_cabinet(&mut d);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    d.app.cabinet_ask(Ask::SetPlate(cab), Some(cab), None, &[]);
    let part = project(&d).parts().next().unwrap().id;
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Holes", |tx| {
            tx.set_property(part, "hole_pattern", Some(Value::Text("4,4,4.2".into())))
        })
        .unwrap();
    let device = novo_layout::model::candidates(project(&d), cab)[0].id;
    let l = layout_of(&d, cab);
    d.app
        .cabinet_ask(Ask::Drop(device, 100.0, 120.0), Some(cab), l, &[]);
    let files = |dir: &std::path::Path| -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".pdf") || n.ends_with(".dxf"))
            .collect();
        names.sort();
        names
    };
    let asks = || [Ask::ExportPlate, Ask::ExportPlateDxf, Ask::ExportDrillPlan];
    for ask in asks() {
        d.app.cabinet_ask(ask, Some(cab), None, &[]);
    }
    let first = files(dir.path());
    assert_eq!(first.len(), 3, "{first:?}");
    for ask in asks() {
        d.app.cabinet_ask(ask, Some(cab), None, &[]);
        let last = d.app.messages().last().unwrap();
        assert!(last.text.starts_with("Replaced"), "{}", last.text);
    }
    assert_eq!(files(dir.path()), first, "no numbered copies");
    // The DXF says so too, and keeps a file a CAD program saved since.
    d.app.export_plate_dxf().unwrap();
    let last = d.app.messages().last().unwrap();
    assert!(last.text.starts_with("Replaced"), "{}", last.text);
    let dxf = dir.path().join("Plant +CAB1 plate.dxf");
    std::fs::write(&dxf, "0\nSECTION\n2\nHEADER\n0\nENDSEC\n0\nEOF\n").unwrap();
    let copy = d.app.export_plate_dxf().unwrap();
    assert_eq!(copy, dir.path().join("Plant +CAB1 plate (2).dxf"));
    assert!(
        std::fs::read_to_string(&dxf)
            .unwrap()
            .starts_with("0\nSECTION")
    );
}
