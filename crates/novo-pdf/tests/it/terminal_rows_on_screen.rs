//! The terminal diagram lists every terminal of its strip, on paper and on the screen.
//!
//! On a sheet fitted into a small window the text of a row is enlarged to stay readable, and then
//! it is higher than its row: each second terminal (1, 3, 11 and 6 of eight) was left out for it.

use novo_canvas::label_plan::{Limits, layout};
use novo_canvas::model::{PageScene, PlaceholderArt};
use novo_canvas::{Vec2, Viewport};
use novo_core::{Document, PageKind, Project, Terminal};
use novo_pdf::{DrawOp, PdfOptions, draw_sheets, sheet_content};
use novo_reports::LiveReports;

const LESSON: &str = include_str!("../../../../assets/lessons/connection-screens/project.json");
const REPORT: &str = novo_reports::TerminalDiagram::ID;

/// The lesson's project, with terminal 4 named 11 when `renamed`.
fn project(renamed: bool) -> Project {
    let mut doc = Document::new(Project::from_json(LESSON).unwrap());
    if renamed {
        let four = doc
            .project()
            .terminals()
            .find(|t| t.name == "4")
            .expect("terminal 4")
            .id;
        doc.transact("Rename", |tx| {
            tx.update::<Terminal>(four, |t| t.name = "11".into())
        })
        .unwrap();
    }
    doc.project().clone()
}

/// The names of the strip's terminals: 1 to 3, PE and 4 to 7.
fn names(project: &Project) -> Vec<String> {
    let names: Vec<String> = project.terminals().map(|t| t.name.clone()).collect();
    assert_eq!(names.len(), 8);
    names
}

#[test]
fn a_fitted_sheet_shows_every_terminal_at_every_window_size() {
    for renamed in [false, true] {
        let project = project(renamed);
        let mut reports = LiveReports::standard();
        let sheet = reports
            .generated_sheets(&project)
            .into_iter()
            .find(|s| s.report == REPORT)
            .expect("the diagram's page");
        let page = project.page(sheet.page).unwrap();
        assert!(matches!(page.kind, PageKind::Generated { .. }));
        let drawing = reports.layout_sheet(&project, &sheet).unwrap();
        let mut scene = PageScene::new(&project, page.id, &PlaceholderArt);
        scene.set_sheet(&project, Some(sheet_content(&sheet.name, (1, 1), &drawing)));
        let area = scene.scene().sheet().expect("a sheet").rect;
        // From a canvas so small that the rows are just readable, up to a large one.
        for width in [560.0, 700.0, 900.0, 1100.0, 1500.0, 2400.0] {
            let mut view = Viewport::new(Vec2::new(width, width * 0.6));
            view.fit(&area, 24.0);
            let shown: Vec<(String, f32)> = layout(scene.scene(), &view, &[], Limits::default())
                .into_iter()
                .filter_map(|l| {
                    let label = &scene.scene().get(l.item)?.labels[l.label];
                    let block = label.bold && (label.pos.x - 210.0).abs() < 60.0;
                    let text = l.text.unwrap_or_else(|| label.text.clone());
                    block.then_some((text, l.size))
                })
                .collect();
            let names = names(&project);
            // One size for all of them, not a large and a small one in turn.
            let mut sizes = shown.iter().filter(|s| names.contains(&s.0)).map(|s| s.1);
            let first = sizes.next().unwrap_or_default();
            assert!(
                sizes.all(|s| (s - first).abs() < 0.01),
                "terminals in more than one size in a canvas {width} wide: {shown:?}"
            );
            for name in names {
                assert!(
                    shown.iter().any(|s| s.0 == name),
                    "terminal {name} is not on the sheet in a canvas {width} wide (renamed: {renamed}): {shown:?}"
                );
            }
        }
    }
}

#[test]
fn the_printed_diagram_lists_every_terminal() {
    let project = project(true);
    let sheets = draw_sheets(
        &project,
        &PdfOptions::default(),
        &PlaceholderArt,
        &mut LiveReports::standard(),
    )
    .unwrap();
    let diagram = sheets
        .iter()
        .find(|s| {
            s.ops
                .iter()
                .any(|op| matches!(op, DrawOp::Label(l) if l.text.starts_with("Terminal strip ·")))
        })
        .expect("the diagram's sheet");
    let texts: Vec<&str> = diagram
        .ops
        .iter()
        .filter_map(|op| match op {
            DrawOp::Label(l) => Some(l.text.as_str()),
            _ => None,
        })
        .collect();
    for name in names(&project) {
        assert!(texts.contains(&name.as_str()), "{name} is not printed");
    }
}
