//! The EPLAN interop and PLC dialogs: commands open them, the engine does
//! the work (parts import preview, export options, card layout dialog,
//! PLC overview).

use novo_parts::Catalog;
use novo_plc::{ChannelType, Space, cards};

use crate::actions::Action;
use crate::app::eplan::export::EplanExport;
use crate::app::eplan::import::languages_in;
use crate::app::gate1_tests::Drive;
use crate::app::plc::card::overview;

fn open() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    (dir, d)
}

const PARTS_XML: &str = r#"<?xml version="1.0"?>
<parts>
  <part ORDERNR="2002-1201" MANUFACTURER="WAGO" DESCR1="Terminal block"/>
  <part ORDERNR="3RT2015" MANUFACTURER="Siemens" DESCR1="Contactor"/>
  <part MANUFACTURER="Acme" DESCR1="No number"/>
</parts>"#;

#[test]
fn the_new_commands_are_run_by_the_app() {
    for id in [
        "plc.overview",
        "parts.import_eplan",
        "export.eplan",
        "file.import_crane",
    ] {
        assert!(crate::app::workbench::app_runs(id), "{id}");
    }
}

#[test]
fn an_eplan_parts_export_is_previewed_then_added_to_the_catalog() {
    let (dir, mut d) = open();
    let xml = dir.path().join("parts.xml");
    std::fs::write(&xml, PARTS_XML).unwrap();
    let cat = dir.path().join("catalog.json");
    assert!(d.app.import_eplan_parts_from(&xml, Some(cat.clone())));
    let preview = d
        .app
        .wb
        .interop
        .eplan_parts
        .as_ref()
        .expect("a preview opens");
    assert_eq!(preview.parts().len(), 2);
    assert_eq!(preview.counts(), (2, 0, 0));
    // Nothing is saved before the person adds.
    assert!(!cat.exists());
    d.frame();
    assert!(d.app.confirm_eplan_parts());
    let saved = Catalog::load(&cat).unwrap();
    assert_eq!(saved.parts().len(), 2);
    assert!(d.app.wb.interop.eplan_parts.is_none());
    // The same file again: everything is already there as it is.
    assert!(d.app.import_eplan_parts_from(&xml, Some(cat)));
    assert_eq!(
        d.app.wb.interop.eplan_parts.as_ref().unwrap().counts(),
        (0, 0, 2)
    );
}

#[test]
fn the_delimited_eplan_export_is_read_and_rejects_are_counted() {
    let (dir, mut d) = open();
    let csv = dir.path().join("parts.csv");
    std::fs::write(
        &csv,
        "Part number;Manufacturer;Description 1\nA-1;Acme;Relay\n;Acme;Nothing\n",
    )
    .unwrap();
    assert!(
        d.app
            .import_eplan_parts_from(&csv, Some(dir.path().join("c.json")))
    );
    let p = d.app.wb.interop.eplan_parts.as_ref().unwrap();
    assert_eq!(p.parts().len(), 1);
    assert_eq!(p.rejected(), 1);
}

#[test]
fn a_file_with_no_parts_says_so_and_opens_nothing() {
    let (dir, mut d) = open();
    let f = dir.path().join("empty.xml");
    std::fs::write(&f, "<root><a/></root>").unwrap();
    assert!(
        !d.app
            .import_eplan_parts_from(&f, Some(dir.path().join("c.json")))
    );
    assert!(d.app.wb.interop.eplan_parts.is_none());
    assert!(d.app.messages().last().unwrap().text.contains("No parts"));
}

#[test]
fn languages_are_found_in_multi_language_texts() {
    let text = "<x>en_US@Page;de_DE@Seite;</x> <y>nl_NL@Pagina;</y> a@b";
    assert_eq!(languages_in(text), ["de_DE", "en_US", "nl_NL"]);
    assert!(languages_in("<plain/>").is_empty());
}

#[test]
fn the_export_command_opens_the_options_and_remembers_them() {
    let (_dir, mut d) = open();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "export.eplan", None);
    d.frame();
    let form = d
        .app
        .wb
        .interop
        .eplan_export
        .as_mut()
        .expect("options open");
    form.lang = "nl_NL".into();
    d.app.wb.exports.last = None;
    let written = d.app.confirm_eplan_export();
    assert_eq!(
        d.app
            .wb
            .interop
            .eplan_export_last
            .as_ref()
            .map(|f| f.lang.as_str()),
        Some("nl_NL")
    );
    assert_eq!(
        EplanExport {
            lang: "nl_NL".into(),
            ..EplanExport::default()
        }
        .options()
        .lang,
        "nl_NL"
    );
    // A project with no file exports to Documents, which a test box may lack.
    if let Some(path) = written {
        assert!(path.extension().is_some_and(|e| e == "epj"));
        let _ = std::fs::remove_file(path);
    }
    // The next time it opens on the same choices.
    d.app.run_command(&ctx, "export.eplan", None);
    assert_eq!(
        d.app.wb.interop.eplan_export.as_ref().unwrap().lang,
        "nl_NL"
    );
}

#[test]
fn the_card_dialog_adds_a_card_with_a_chosen_start_and_refuses_an_overlap() {
    let (_dir, mut d) = open();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "plc.add_card", None);
    d.frame();
    let form = d.app.wb.plc.card.as_mut().expect("the dialog opens");
    form.counts = [8, 4, 0, 0, 0];
    form.start_input = "10".into();
    let depth = d.doc().undo_depth();
    assert!(d.app.confirm_plc_card());
    assert_eq!(d.doc().undo_depth(), depth + 1);
    let all = cards(d.doc().project());
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].start[Space::Input as usize], Some(10));
    assert_eq!(all[0].start[Space::Output as usize], Some(0));
    assert_eq!(all[0].channels().count(ChannelType::DigitalInput), 8);

    // A second card on top of the first is refused and the dialog stays.
    d.app.run_command(&ctx, "plc.add_card", None);
    let form = d.app.wb.plc.card.as_mut().unwrap();
    form.counts = [8, 0, 0, 0, 0];
    form.start_input = "10".into();
    assert!(!d.app.confirm_plc_card());
    let problem = d.app.wb.plc.card.as_ref().unwrap().problem.clone();
    assert!(problem.unwrap().contains("overlap"));
    assert_eq!(cards(d.doc().project()).len(), 1);

    // Left empty, the start follows the first card.
    d.app.wb.plc.card.as_mut().unwrap().start_input.clear();
    assert!(d.app.confirm_plc_card());
    assert_eq!(cards(d.doc().project()).len(), 2);
}

#[test]
fn the_command_field_form_still_adds_in_one_step() {
    let (_dir, mut d) = open();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "plc.add_card", Some("DI4 DQ4"));
    assert!(d.app.wb.plc.card.is_none());
    assert_eq!(cards(d.doc().project()).len(), 1);
}

#[test]
fn the_overview_lists_cards_channels_and_addresses() {
    let (_dir, mut d) = open();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "plc.add_card", Some("DI4 DQ2"));
    d.app.run_command(&ctx, "plc.overview", None);
    assert!(d.app.wb.plc.overview);
    d.frame();
    let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
    let (rows, issues) = overview(d.doc().project(), library);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].layout, "DI4 DQ2");
    assert_eq!(rows[0].input.as_deref(), Some("%IB0 to 0"));
    assert_eq!(rows[0].output.as_deref(), Some("%QB0 to 0"));
    assert_eq!(rows[0].channels.len(), 6);
    assert!(rows[0].channels[0].0.contains("DI 0"));
    assert!(issues.is_empty(), "{issues:?}");
}

#[test]
fn a_crane_configurator_folder_is_previewed_with_its_notes_then_imported() {
    let (_dir, mut d) = open();
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../novo-interop/tests/fixtures/crane/output");
    assert!(d.app.import_crane_from(&output));
    let import = d
        .app
        .wb
        .interop
        .eplan_import
        .as_ref()
        .expect("a preview opens");
    let text = import.plan.report().text();
    assert!(text.contains("version 2"), "{text}");
    assert!(text.contains("Exact (as the file writes it)"), "{text}");
    assert!(d.app.confirm_eplan_import());
    let doc = d.app.backend.document().unwrap();
    assert_eq!(doc.project().cables().count(), 2);
    assert_eq!(doc.project().info().name, "DEMO-1 Demo slewing crane");
}

#[test]
fn a_folder_without_a_project_is_refused_in_words() {
    let (dir, mut d) = open();
    assert!(!d.app.import_crane_from(dir.path()));
    assert!(d.app.wb.interop.eplan_import.is_none());
}

/// An invented article file: junk, then zlib records with tagged fields.
fn article_file(articles: &[&[(u8, &str)]]) -> Vec<u8> {
    use flate2::{Compression, write::ZlibEncoder};
    use std::io::Write;
    let mut out = b"INVENTED\0".to_vec();
    for fields in articles {
        let mut raw = vec![1u8, 0];
        for (tag, text) in *fields {
            raw.push(*tag);
            raw.extend_from_slice(b"U\0\0");
            raw.extend_from_slice(text.as_bytes());
            raw.push(0);
        }
        let mut z = ZlibEncoder::new(Vec::new(), Compression::fast());
        z.write_all(&raw).unwrap();
        out.extend_from_slice(&[0xaa, 0x00]);
        out.extend_from_slice(&z.finish().unwrap());
    }
    out
}

/// Runs frames until the worker thread has delivered the preview.
fn wait_for_preview(d: &mut Drive) {
    for _ in 0..200 {
        d.frame();
        if d.app.wb.interop.eplan_parts_job.is_none() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("the worker thread did not finish");
}

#[test]
fn a_parts_database_is_read_on_a_worker_merged_by_maker_and_the_names_are_kept() {
    let (dir, mut d) = open();
    let file = dir.path().join("Articles.eod");
    std::fs::write(
        &file,
        article_file(&[
            &[
                (0xf1, "SE.AA100"),
                (0xf4, "nl_NL@Relais;en_US@Relay"),
                (0xfc, "80"),
                (0xfd, "20"),
                (0xfe, "70"),
            ],
            &[(0xf1, "SCHNEI.AA200"), (0xf4, "en_US@Contactor")],
            &[(0xf1, "XQZ.W1"), (0xf4, "en_US@Widget")],
        ]),
    )
    .unwrap();
    let cat = dir.path().join("catalog.json");
    d.app
        .start_eplan_parts_job(std::slice::from_ref(&file), Some(cat.clone()));
    // The preview is not there until the worker is done; nothing is saved.
    assert!(d.app.wb.interop.eplan_parts_job.is_some());
    wait_for_preview(&mut d);
    let preview = d
        .app
        .wb
        .interop
        .eplan_parts
        .as_mut()
        .expect("a preview opens");
    let makers: Vec<_> = preview
        .parts()
        .iter()
        .map(|p| p.manufacturer.clone())
        .collect();
    assert_eq!(makers, ["Schneider Electric", "Schneider Electric", "XQZ"]);
    assert!(!cat.exists());
    // The person names the unknown code; the preview follows.
    preview.name_maker("XQZ", "Example Works");
    let existing = Catalog::default();
    preview.reread_for_test(&existing);
    assert_eq!(preview.parts()[2].manufacturer, "Example Works");
    assert!(d.app.confirm_eplan_parts());
    let saved = Catalog::load(&cat).unwrap();
    assert_eq!(saved.parts().len(), 3);
    // Each part says which file it came from and when, so the Review queue can group by file.
    for part in saved.parts() {
        let from = part.provenance.as_ref().expect("provenance");
        assert_eq!(from.file, "Articles.eod");
        assert!(!from.imported.is_empty());
    }
    // The name is kept for the next import.
    d.app
        .start_eplan_parts_job(std::slice::from_ref(&file), Some(cat));
    wait_for_preview(&mut d);
    let again = d.app.wb.interop.eplan_parts.as_ref().unwrap();
    assert_eq!(again.parts()[2].manufacturer, "Example Works");
    assert_eq!(again.counts(), (0, 0, 3));
}

#[test]
fn a_file_that_is_no_parts_database_reports_it_and_opens_nothing() {
    let (dir, mut d) = open();
    let file = dir.path().join("broken.adb");
    std::fs::write(&file, b"nothing compressed in here").unwrap();
    d.app
        .start_eplan_parts_job(std::slice::from_ref(&file), Some(dir.path().join("c.json")));
    wait_for_preview(&mut d);
    assert!(d.app.wb.interop.eplan_parts.is_none());
    assert!(d.app.messages().last().unwrap().text.contains("No parts"));
}

const PORTAL_PART: &str = r#"<partsmanagement length-unit="mm">
  <part partnr="ACM.TB-2.5" ordernr="TB-2.5" manufacturer="Acme" descr1="en_US@Terminal;"
        width="5,2" height="48" depth="36" colour="grey"/>
</partsmanagement>"#;
const PORTAL_POINTS: &str = r#"<partsmanagement>
  <connectionpoints partnr="ACM.TB-2.5">
    <connectionpoint name="1" x="0" y="-24" z="18" crosssectionmin="0,2 mm2" crosssectionmax="4 mm2" torquemax="0,6 Nm"/>
  </connectionpoints>
</partsmanagement>"#;
const PORTAL_DRILL: &str = r#"<partsmanagement>
  <construction partnr="ACM.TB-2.5"><drill x="0" y="0" diameter="4,2"/></construction>
</partsmanagement>"#;

#[test]
fn maker_parts_xml_files_are_read_together_and_say_what_was_assumed() {
    let (dir, mut d) = open();
    let paths: Vec<_> = [
        ("ACM.TB-2.5.part.xml", PORTAL_PART),
        ("ACM.TB-2.5.connectionpoints.xml", PORTAL_POINTS),
        ("ACM.TB-2.5.construction.xml", PORTAL_DRILL),
    ]
    .into_iter()
    .map(|(n, t)| {
        let p = dir.path().join(n);
        std::fs::write(&p, t).unwrap();
        p
    })
    .collect();
    let cat = dir.path().join("catalog.json");
    assert!(
        d.app
            .import_eplan_parts_from_files(&paths, Some(cat.clone()))
    );
    let preview = d
        .app
        .wb
        .interop
        .eplan_parts
        .as_ref()
        .expect("a preview opens");
    assert_eq!(preview.parts().len(), 1);
    assert_eq!(preview.parts()[0].terminals.len(), 1);
    assert_eq!(preview.parts()[0].drilling.len(), 1);
    assert!(
        preview
            .portal_assumptions()
            .iter()
            .any(|a| a.contains("maker's own frame"))
    );
    // The dialog draws without panicking and nothing is saved before Add.
    d.frame();
    assert!(!cat.exists());
    assert!(d.app.confirm_eplan_parts());
    let saved = Catalog::load(&cat).unwrap();
    assert_eq!(saved.parts().len(), 1);
    assert_eq!(saved.parts()[0].terminals[0].torque_nm, Some((0.6, 0.6)));
    assert_eq!(saved.parts()[0].drilling[0].diameter_mm, Some(4.2));
}

#[test]
fn several_files_that_are_not_maker_xml_are_refused_with_the_reason() {
    let (dir, mut d) = open();
    let a = dir.path().join("a.csv");
    let b = dir.path().join("b.csv");
    std::fs::write(&a, "Part number;Manufacturer\nA;B\n").unwrap();
    std::fs::write(&b, "Part number;Manufacturer\nC;D\n").unwrap();
    assert!(
        !d.app
            .import_eplan_parts_from_files(&[a, b], Some(dir.path().join("c.json")))
    );
    assert!(
        d.app
            .messages()
            .last()
            .unwrap()
            .text
            .contains("maker parts XML")
    );
}
