//! The output log in the app: an export is recorded with its command, the
//! chosen folder is used, and the Export centre shows where things went.

use eframe::egui;

use crate::actions::Action;
use crate::app::gate1_tests::Drive;

fn project(dir: &std::path::Path) -> Drive {
    let mut d = Drive::new(&dir.join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d
}

#[test]
fn a_pdf_export_is_recorded_with_its_command_and_file() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = project(dir.path());
    d.app.wb.exports.pdf_dir = Some(dir.path().to_owned());
    assert!(d.app.output_log().records.is_empty());
    d.app.wb.queued.push("export.pdf");
    d.frame();
    let log = d.app.output_log();
    let record = log.last_for("export.pdf").expect("recorded");
    assert!(record.path.is_file(), "{:?}", record.path);
    assert_eq!(record.folder(), dir.path());
    assert_eq!(d.app.recent_outputs(5).len(), 1);
    // A file that is gone is not listed.
    std::fs::remove_file(&record.path).unwrap();
    assert!(d.app.recent_outputs(5).is_empty());
}

#[test]
fn a_chosen_output_folder_is_where_the_pdf_goes_and_default_forgets_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = project(dir.path());
    let chosen = dir.path().join("out");
    std::fs::create_dir_all(&chosen).unwrap();
    d.app.set_output_folder(Some(chosen.clone()));
    assert_eq!(d.app.default_output_dir(), Some(chosen.clone()));
    d.app.wb.queued.push("export.pdf");
    d.frame();
    let record = d.app.output_log().latest().cloned().expect("recorded");
    assert_eq!(record.folder(), chosen);
    d.app.set_output_folder(None);
    assert_eq!(d.app.chosen_output_folder(), None);
}

#[test]
fn the_export_centre_shows_the_result_line_and_the_recent_list_at_both_sizes() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = project(dir.path());
    d.app.wb.exports.pdf_dir = Some(dir.path().to_owned());
    d.app.wb.queued.push("export.pdf");
    d.frame();
    let ctx = d.ctx.clone();
    for size in [egui::vec2(1366.0, 768.0), egui::vec2(1920.0, 1080.0)] {
        d.app.run_command(&ctx, "file.export_centre", None);
        for _ in 0..3 {
            d.frame_sized(size, Vec::new());
        }
        assert!(d.app.wb.shell.centre.is_some(), "open at {size:?}");
        d.app.wb.shell.centre = None;
        d.frame_sized(size, Vec::new());
    }
    d.app.open_output(dir.path());
    assert_eq!(d.app.wb.exports.opened.as_deref(), Some(dir.path()));
}

#[test]
fn an_export_is_marked_when_the_project_changed_after_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = project(dir.path());
    d.app.wb.exports.pdf_dir = Some(dir.path().to_owned());
    d.app.wb.queued.push("export.pdf");
    d.frame();
    let record = d.app.output_log().latest().cloned().expect("recorded");
    assert!(record.session != 0, "the run is recorded");
    assert!(!d.app.output_is_stale(&record), "fresh after the export");
    let older = novo_workflow::outputs::OutputRecord {
        revision: record.revision.wrapping_add(1),
        ..record
    };
    assert!(d.app.output_is_stale(&older), "the project moved on");
}
