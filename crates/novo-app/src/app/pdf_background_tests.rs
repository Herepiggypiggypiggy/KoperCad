//! The PDF of a big project is written on a worker thread, so the window keeps
//! drawing while it runs (T15, `docs/PERFORMANCE.md`).

use crate::actions::Action;
use crate::app::gate1_tests::Drive;

fn big_saved_project(dir: &std::path::Path) -> Drive {
    let mut d = Drive::new(&dir.join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let page = d.app.current_page().expect("a page is shown");
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Many symbols", |tx| {
            for i in 0..1600 {
                tx.place_symbol(
                    page,
                    "iec/contacts/no",
                    novo_core::Placement::at(novo_core::Point::new(10.0 * (i % 100) as f64, 20.0)),
                    vec![
                        novo_core::Pin::new("1", 0.0, 0.0),
                        novo_core::Pin::new("2", 0.0, 10.0),
                    ],
                    novo_core::SymbolRole::Unassigned,
                )?;
            }
            Ok(())
        })
        .unwrap();
    assert!(d.app.save_to(&dir.join("Big.novo")));
    d.app.wb.exports.pdf_dir = Some(dir.to_owned());
    d
}

#[test]
fn a_big_projects_pdf_is_written_in_the_background_and_reported_when_done() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = big_saved_project(dir.path());
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "export.pdf", None);
    assert!(
        d.app.wb.exports.pdf_job.is_some(),
        "a big project starts a worker instead of writing on this thread"
    );
    // A second press while it runs does not start another.
    d.app.run_command(&ctx, "export.pdf", None);
    for _ in 0..600 {
        d.frame();
        if d.app.wb.exports.pdf_job.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(d.app.wb.exports.pdf_job.is_none(), "the export finished");
    let path = d.app.wb.exports.last.clone().expect("its path is reported");
    let bytes = std::fs::read(&path).unwrap();
    assert!(bytes.starts_with(b"%PDF"), "a PDF was written");
}

#[test]
fn a_small_projects_pdf_is_still_written_before_the_command_returns() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    assert!(d.app.save_to(&dir.path().join("Plant.novo")));
    d.app.wb.exports.pdf_dir = Some(dir.path().to_owned());
    d.app.run_command(&ctx, "export.pdf", None);
    assert!(d.app.wb.exports.pdf_job.is_none());
    assert!(d.app.wb.exports.last.is_some());
}

#[test]
fn the_options_dialog_button_also_writes_a_big_projects_pdf_in_the_background() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = big_saved_project(dir.path());
    d.app
        .export_pdf_with_choice_in_background(&Default::default());
    assert!(d.app.wb.exports.pdf_job.is_some(), "a worker was started");
    for _ in 0..600 {
        d.frame();
        if d.app.wb.exports.pdf_job.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(d.app.wb.exports.pdf_job.is_none(), "the export finished");
    let path = d.app.wb.exports.last.clone().expect("its path is reported");
    assert!(std::fs::read(&path).unwrap().starts_with(b"%PDF"));
}
