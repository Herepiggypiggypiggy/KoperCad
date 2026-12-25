//! The Languages window and the report language: found through the File
//! menu and the palette, saved in the project, one undo step, used by the
//! PDF options.

use novo_reports::i18n::{self, ProjectTable};
use novo_tests::motor_starter;

use super::{Source, missing_as_text, rows};
use crate::actions::Action;
use crate::app::gate1_tests::Drive;

fn open() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    motor_starter(d.app.backend.document_mut().unwrap()).unwrap();
    d.frame();
    (dir, d)
}

#[test]
fn the_command_is_in_the_project_centre_and_opens_the_window() {
    assert!(novo_workflow::commands::is_known("project.languages"));
    assert!(crate::app::workbench::app_runs("project.languages"));
    assert_eq!(
        novo_workflow::centres::Centre::of("project.languages"),
        Some(novo_workflow::centres::Centre::Project)
    );
    let (_dir, mut d) = open();
    d.app.wb.queued.push("project.languages");
    d.frame();
    assert!(d.app.wb.project.languages.is_some());
    d.app.wb.queued.push("project.languages");
    d.frame();
    assert!(d.app.wb.project.languages.is_none());
}

#[test]
fn choosing_a_language_is_saved_in_the_project_and_undone_in_one_step() {
    let (_dir, mut d) = open();
    assert!(d.app.report_translator().is_english());
    d.app.set_report_language("nl");
    let project = d.app.backend.document().unwrap().project().clone();
    assert_eq!(i18n::language_of(&project), "nl");
    assert_eq!(d.app.report_translator().tr("Wire list"), "Draadlijst");
    d.app.backend.document_mut().unwrap().undo().unwrap();
    assert!(d.app.report_translator().is_english());
}

#[test]
fn rows_list_missing_texts_and_project_entries_win() {
    let (_dir, mut d) = open();
    let mut table = ProjectTable::default();
    let _ = table.put_language(i18n::Catalog::new("de", "Deutsch"));
    table.set("de", "Wire list", "Drahtliste").unwrap();
    d.app.set_translation_table("Add language", &table);
    d.app.set_report_language("de");
    let project = d.app.backend.document().unwrap().project().clone();
    let tr = d.app.report_translator();
    let list = rows(&project, &tr);
    let wire = list.iter().find(|r| r.english == "Wire list").unwrap();
    assert_eq!(
        (wire.source, wire.text.as_str()),
        (Source::Project, "Drahtliste")
    );
    let device = list.iter().find(|r| r.english == "Device list").unwrap();
    assert_eq!(device.source, Source::Missing);
    assert!(missing_as_text(&list).contains("Device list\t"));

    // Dutch has nothing missing in this project.
    d.app.set_report_language("nl");
    let project = d.app.backend.document().unwrap().project().clone();
    let list = rows(&project, &d.app.report_translator());
    assert!(
        list.iter().all(|r| r.source != Source::Missing),
        "{}",
        missing_as_text(&list)
    );
}

#[test]
fn a_translation_that_drops_a_placeholder_is_not_saved() {
    let mut table = ProjectTable::default();
    assert!(table.set("nl", "Line {n}", "Regel").is_err());
    assert!(table.language("nl").is_none());
}

#[test]
fn a_language_file_is_saved_and_loaded_back() {
    let (dir, mut d) = open();
    // English has nothing to export.
    assert_eq!(
        d.app.export_language_file(&dir.path().join("en.json")),
        None
    );
    d.app.set_report_language("nl");
    let path = dir.path().join("nl.kopercad-lang.json");
    let count = d.app.export_language_file(&path).expect("written");
    assert!(count > 100);

    // Someone else's file: a new language, one entry breaking a placeholder.
    let other = dir.path().join("de.json");
    std::fs::write(
        &other,
        r#"{"code":"DE","name":"Deutsch","entries":{"Wire list":"Drahtliste","Line {n}":"Zeile"}}"#,
    )
    .unwrap();
    assert!(d.app.import_language_file(&other));
    let tr = d.app.report_translator();
    assert_eq!(tr.code(), "de");
    assert_eq!(tr.tr("Wire list"), "Drahtliste");
    assert_eq!(tr.tr("Line 2"), "Line 2", "the bad entry was left out");

    // Loading again keeps the project's own entries, and is one undo step.
    d.app.set_report_language("nl");
    let mut table = ProjectTable::of_project(d.app.backend.document().unwrap().project());
    table.set("de", "Wire list", "Eigene Drahtliste").unwrap();
    d.app.set_translation_table("Edit", &table);
    assert!(d.app.import_language_file(&other));
    assert_eq!(
        d.app.report_translator().tr("Wire list"),
        "Eigene Drahtliste"
    );
    assert_eq!(d.app.report_translator().code(), "de");
    d.app.backend.document_mut().unwrap().undo().unwrap();
    assert_eq!(
        d.app.report_translator().code(),
        "nl",
        "one step undoes both"
    );

    assert!(!d.app.import_language_file(&dir.path().join("missing.json")));
    std::fs::write(dir.path().join("bad.json"), "nope").unwrap();
    assert!(!d.app.import_language_file(&dir.path().join("bad.json")));
}

/// A PDF writer that keeps the default `language` prints English whatever
/// the project says. Every `ReportPdfOptions { .. }` in the app must set it.
#[test]
fn every_pdf_options_construction_sets_the_language() {
    // The area folders (`app/emc/`, `app/reports/`, ...) count too.
    fn rust_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                rust_files(&path, out);
            } else {
                out.push(path);
            }
        }
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/app");
    let mut files = Vec::new();
    rust_files(&dir, &mut files);
    let mut checked = 0;
    for path in files {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if !name.ends_with(".rs")
            || name.ends_with("_tests.rs")
            || name == "tests.rs"
            || name == "area_tests.rs"
        {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        // Everything before the unit tests of the file.
        let code = text.split("#[cfg(test)]").next().unwrap();
        let mut rest = code;
        while let Some(i) = rest.find("ReportPdfOptions {") {
            let tail = &rest[i..];
            let end = tail.find("..").map_or(tail.len(), |e| e + 2);
            if !tail.starts_with("ReportPdfOptions {\n") && !tail.starts_with("ReportPdfOptions { ")
            {
                rest = &tail[1..];
                continue;
            }
            let body = &tail[..end.min(tail.len())];
            // The struct definition and `-> ReportPdfOptions {` are not constructions.
            let before = &rest[..i];
            if !before.trim_end().ends_with("->") && !before.trim_end().ends_with("struct") {
                checked += 1;
                assert!(body.contains("language"), "{name}: {body}");
            }
            rest = &tail[1..];
        }
    }
    assert!(checked >= 5, "found {checked} constructions");
}

#[test]
fn the_reports_window_exports_in_the_project_language() {
    use crate::app::reports::view::ReportFormat;
    let (dir, mut d) = open();
    // Saved under a name, reports are exported next to the file.
    assert!(d.app.name_and_save(&dir.path().join("plant.novo")));
    d.app.set_report_language("nl");
    let csv = d
        .app
        .export_report("devices", ReportFormat::Csv)
        .expect("csv");
    let pdf = d
        .app
        .export_report("devices", ReportFormat::Pdf)
        .expect("pdf");
    let csv_text = std::fs::read_to_string(&csv).unwrap();
    let doc = lopdf::Document::load(&pdf).unwrap();
    let pages: Vec<u32> = doc.get_pages().keys().copied().collect();
    let pdf_text = doc.extract_text(&pages).unwrap();
    let _ = std::fs::remove_file(&csv);
    let _ = std::fs::remove_file(&pdf);
    assert!(csv_text.contains("Omschrijving"), "{csv_text}");
    assert!(!csv_text.contains("Description"), "{csv_text}");
    assert!(pdf_text.contains("Apparatenlijst"), "{pdf_text}");
}

#[test]
fn the_decimal_sign_is_set_per_language_and_undone_in_one_step() {
    let (_dir, mut d) = open();
    d.app.set_report_language("nl");
    assert_eq!(d.app.report_translator().decimal(), ',');
    let mut table = ProjectTable::of_project(d.app.backend.document().unwrap().project());
    table.set_decimal("nl", '.');
    d.app.set_translation_table("Set decimal sign", &table);
    assert_eq!(d.app.report_translator().decimal(), '.');
    // The choice is stored with the project and does not disturb entries.
    let back = ProjectTable::of_project(d.app.backend.document().unwrap().project());
    assert_eq!(back.language("nl").unwrap().decimal_char(), Some('.'));
    assert_eq!(d.app.report_translator().tr("Wire list"), "Draadlijst");
    d.app.backend.document_mut().unwrap().undo().unwrap();
    assert_eq!(d.app.report_translator().decimal(), ',');
}

#[test]
fn a_drawing_text_is_translated_in_the_window_and_the_drawing_shows_it() {
    use super::drawings::{Ask, texts};
    let (_dir, mut d) = open();
    let project = |d: &Drive| d.app.backend.document().unwrap().project().clone();
    let all = novo_canvas::model::drawing_texts(&project(&d));
    let typed = all.first().expect("the pages have titles").clone();
    d.app
        .drawing_language_ask(Ask::Show(Some("nl".into())), &ProjectTable::default());
    let p = project(&d);
    assert!(
        texts(&p, &ProjectTable::of_project(&p), "nl")
            .iter()
            .all(|(_, t)| t.is_empty())
    );
    let why = d.app.drawing_language_ask(
        Ask::Translate(typed.clone(), "Vertaald".into()),
        &ProjectTable::default(),
    );
    assert_eq!(why, None);
    let p = project(&d);
    let language = novo_canvas::model::DrawingLanguage::of_project(&p).unwrap();
    assert_eq!(language.shown(&typed, " / "), "Vertaald");
    d.app
        .drawing_language_ask(Ask::Both(true), &ProjectTable::default());
    let p = project(&d);
    let language = novo_canvas::model::DrawingLanguage::of_project(&p).unwrap();
    assert_eq!(language.shown(&typed, " / "), format!("{typed} / Vertaald"));
    // The reports keep their own language.
    assert_eq!(i18n::language_of(&p), "en");
    d.app
        .drawing_language_ask(Ask::Show(None), &ProjectTable::default());
    assert_eq!(
        novo_canvas::model::DrawingLanguage::of_project(&project(&d)),
        None
    );
    // The window draws both halves.
    d.app.wb.queued.push("project.languages");
    d.frame();
    d.app.wb.project.languages.as_mut().unwrap().half = 1;
    d.frame();
    assert!(d.app.wb.project.languages.is_some());
}

#[test]
fn a_translator_gets_a_list_and_the_filled_in_one_comes_back_in_one_step() {
    use super::drawings::{Ask, texts};
    use novo_interop::sheets::{read_grid, write_grid};
    let (dir, mut d) = open();
    let project = |d: &Drive| d.app.backend.document().unwrap().project().clone();
    d.app
        .drawing_language_ask(Ask::Show(Some("nl".into())), &ProjectTable::default());
    let path = dir.path().join("texts-nl.xlsx");
    let all = texts(&project(&d), &ProjectTable::default(), "nl");
    assert!(all.len() > 1);
    assert_eq!(d.app.save_translator_list(&path), Some(all.len()));
    let mut rows = read_grid(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(rows.len(), all.len() + 1);
    // One is filled in, one stays empty, and one text is not in the drawings.
    rows[1][1] = "Vertaald".into();
    rows.push(vec!["Nowhere drawn".into(), "Nergens".into()]);
    std::fs::write(&path, write_grid(&rows).unwrap()).unwrap();
    let read = d.app.read_translator_list(&path).unwrap();
    assert_eq!((read.taken, read.gone), (1, 1));
    let now = |d: &Drive| {
        let p = project(d);
        texts(&p, &ProjectTable::of_project(&p), "nl")[0].1.clone()
    };
    assert_eq!(now(&d), "Vertaald");
    d.app.backend.document_mut().unwrap().undo().unwrap();
    assert_eq!(now(&d), "");
    // The same from Excel's CSV.
    let csv = dir.path().join("texts.csv");
    let typed = all[0].0.replace('"', "\"\"");
    std::fs::write(
        &csv,
        format!("Text;Nederlands\r\n\"{typed}\";Ook vertaald\r\n"),
    )
    .unwrap();
    assert_eq!(d.app.read_translator_list(&csv).unwrap().taken, 1);
    assert_eq!(now(&d), "Ook vertaald");
    let none = dir.path().join("none.xlsx");
    assert!(d.app.read_translator_list(&none).is_err());
}
