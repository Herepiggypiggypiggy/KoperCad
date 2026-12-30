//! What the LEA-105 lessons (first-checks, first-generated-pages, first-bom, first-pdf, first-handover)
//! say about the built-in example project ("@example", the motor starter): the problem list, the generated
//! pages, the bill of materials, the PDF message and the handover folder, read back from the program.

use std::path::Path;

use novo_reports::{Cell, ReportOutput};

use crate::actions::Action;
use crate::app::gate1_tests::Drive;

/// The example with a lesson that shows the design checks open (the pill and the list).
fn example_with_checks() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    // No wall-clock auto-advance while the test works: a ticked step moves on after `advance_after`, and
    // on a slow machine the next step (and its planted fault) arrived mid-test (KOP-402 flake).
    d.app.learn.advance_after = std::time::Duration::from_secs(3600);
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    d.app.start_lesson("first-checks");
    d.frame();
    d.frame();
    (dir, d)
}

fn texts(out: &ReportOutput) -> Vec<Vec<String>> {
    out.sections
        .iter()
        .take(1)
        .flat_map(|s| s.rows.iter())
        .map(|r| {
            r.cells
                .iter()
                .map(|c| match c {
                    Cell::Empty => String::new(),
                    Cell::Text(t) => t.clone(),
                    Cell::Int(i) => i.to_string(),
                    Cell::Number(n) => n.to_string(),
                })
                .collect()
        })
        .collect()
}

fn report(d: &Drive, id: &str) -> ReportOutput {
    let project = d.app.backend.document().unwrap().project();
    novo_reports::generate_all(project)
        .into_iter()
        .find(|o| o.report == id)
        .unwrap_or_else(|| panic!("no report {id}"))
}

fn pdf_text(path: &Path) -> String {
    let pdf = lopdf::Document::load_mem(&std::fs::read(path).unwrap()).unwrap();
    pdf.get_pages()
        .keys()
        .map(|n| pdf.extract_text(&[*n]).unwrap_or_default())
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn the_starter_reports_one_warning_and_eight_infos_as_first_checks_says() {
    let (_dir, mut d) = example_with_checks();
    let problems = d.app.shown_problems().to_vec();
    let summary = novo_checks::Summary::of(&problems);
    assert_eq!(
        (summary.errors, summary.warnings, summary.infos),
        (0, 1, 8),
        "0 errors, 1 warning, 8 infos"
    );
    let messages: Vec<&str> = problems.iter().map(|p| p.message.as_str()).collect();
    assert!(
        messages
            .iter()
            .any(|m| m.contains("door of +CAB needs 42 mm more room in front")),
        "the warning is about the door of +CAB: {messages:?}"
    );
    assert!(
        messages.iter().any(|m| m.starts_with("20 wires")),
        "the note the lesson waives starts with 20 wires: {messages:?}"
    );
    assert!(messages.iter().any(|m| m.contains("=A1-W0 has no part")));
    let open = messages
        .iter()
        .filter(|m| m.contains(" not checked for "))
        .count();
    assert_eq!(open, 5, "{messages:?}");
}

#[test]
fn the_contents_lists_ten_pages_and_eleven_after_a_new_page() {
    let (_dir, mut d) = example_with_checks();
    let toc = report(&d, "toc");
    let rows = texts(&toc);
    let pages: Vec<&str> = rows.iter().map(|r| r[0].as_str()).collect();
    assert_eq!(
        pages,
        ["0", "1", "2", "10a", "10b", "20", "30", "40a", "40b", "50"],
        "10 pages: 1 and 2 drawn, the rest written"
    );
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "page.new", None);
    d.frame();
    let rows = texts(&report(&d, "toc"));
    assert_eq!(rows.len(), 11, "11 pages after adding one");
    assert!(
        rows.iter().any(|r| r[0] == "1a"),
        "the new page is 1a: {rows:?}"
    );
}

#[test]
fn the_device_list_has_nine_devices_and_the_wire_list_25_connections() {
    let (_dir, d) = example_with_checks();
    assert_eq!(texts(&report(&d, "devices")).len(), 9, "9 devices");
    let wires = report(&d, "wires");
    let first = wires.sections.first().unwrap();
    assert!(
        first.title.contains("25 CONNECTIONS") || first.title.contains("25 connections"),
        "the first section says 25 connections: {}",
        first.title
    );
    assert_eq!(first.rows.len(), 25, "25 rows in the wire list");
}

#[test]
fn the_bill_of_materials_has_seven_terminal_blocks_and_the_supply_cable_without_a_part() {
    let (_dir, d) = example_with_checks();
    let bom = report(&d, "bom");
    let rows = texts(&bom);
    let block = rows
        .iter()
        .find(|r| r.iter().any(|c| c == "3044076"))
        .expect("terminal block 3044076");
    assert_eq!(block[0], "2", "row 2");
    assert_eq!(block[1], "7", "quantity 7");
    let without: Vec<_> = bom
        .sections
        .iter()
        .filter(|s| s.title.to_lowercase().contains("without parts"))
        .flat_map(|s| s.rows.iter())
        .collect();
    assert_eq!(
        without.len(),
        2,
        "the strip's N terminals and the supply cable"
    );
    let cell = |c: &Cell| match c {
        Cell::Text(t) => t.clone(),
        _ => String::new(),
    };
    assert_eq!(cell(&without[0].cells[0]), "=A1+CAB-X0");
    assert_eq!(cell(&without[0].cells[1]), "Terminals N have no part");
    assert_eq!(cell(&without[1].cells[0]), "=A1-W0");
    assert_eq!(cell(&without[1].cells[1]), "Supply cable 4G4");
}

#[test]
fn the_handover_folder_holds_what_first_handover_names() {
    let (dir, mut d) = example_with_checks();
    let folder = dir.path().join("handover");
    assert!(d.app.export_handover_to(&folder).is_some());
    let names: std::collections::BTreeSet<String> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    for name in [
        "0 Contents.pdf",
        "1 Drawing set.pdf",
        "2 Revisions.pdf",
        "3 Parts list.pdf",
        "4 Wire list.pdf",
        "5 Terminal plan.pdf",
        "6 Cable schedule.pdf",
        "8 Safety functions.pdf",
        "9 Lists.xlsx",
        "12 Safety documentation.pdf",
        "Workshop",
    ] {
        assert!(names.contains(name), "the folder lacks {name}: {names:?}");
    }
    for left_out in [
        "7 Commissioning record.pdf",
        "10 Review notes.pdf",
        "11 Assembly documents.pdf",
    ] {
        assert!(!names.contains(left_out), "{left_out} should be left out");
    }
    let contents = pdf_text(&folder.join("0 Contents.pdf"));
    for line in [
        "7 Commissioning record.pdf",
        "Left out: commissioning has not",
        "Left out: review notes are",
        "Left out: no assembly data",
        "Drawing, device and terminal lists Exact",
        "Wire lengths Estimate",
        "Parts list Incomplete",
        "1 warning open",
        "Handed over with open problems: 1 warning",
    ] {
        assert!(contents.contains(line), "the contents page lacks: {line}");
    }
}

#[test]
fn the_drawing_pdf_ends_with_a_design_checks_page_naming_the_warning() {
    let (dir, mut d) = example_with_checks();
    d.app.wb.exports.pdf_dir = Some(dir.path().to_owned());
    let path = d.app.export_pdf().expect("project pdf");
    let text = pdf_text(&path);
    assert!(text.contains("Design checks"), "no Design checks page");
    assert!(text.contains("door"), "the door warning is not on it");
}

/// Lessons that walk the learner through the handover question need an open error or warning
/// in their starting project, or the package is written at once and no question appears (B7-413).
#[test]
fn every_lesson_that_waits_for_the_handover_question_starts_with_an_open_problem() {
    for id in ["first-handover", "handover-package", "tin-doc-handover-set"] {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.app.learn.use_progress_file(dir.path().join("learn.json"));
        d.app.start_lesson(id);
        for _ in 0..3 {
            d.frame();
        }
        assert!(
            d.app
                .problems()
                .iter()
                .any(|p| p.severity != novo_checks::Severity::Info),
            "{id}: nothing is open, so the handover asks no question"
        );
    }
}
