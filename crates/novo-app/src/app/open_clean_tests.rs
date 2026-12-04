//! Opening, saving and making a cabinet leave the project as the person
//! left it: no pages added behind their back, no "Unsaved changes" after a
//! plain open, one page shown per cabinet.

use eframe::egui;
use novo_core::DeviceTag;

use super::gate1_tests::Drive;
use crate::actions::Action;

fn project_with_a_strip(dir: &std::path::Path) -> (Drive, std::path::PathBuf) {
    let mut d = Drive::new(&dir.join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let doc = d.app.backend.document_mut().unwrap();
    let (_, changes) = doc
        .transact("A strip", |tx| {
            let strip = tx.add_terminal_strip(DeviceTag::parse("-X1").unwrap())?;
            tx.add_terminal(strip, "1").map(drop)
        })
        .unwrap();
    d.app.changed_outside_canvas(&changes);
    let path = dir.join("plant.kopercad");
    assert!(d.app.save_to(&path));
    d.app.run(&ctx, Action::CloseProject);
    d.frame();
    (d, path)
}

fn page_count(d: &Drive) -> usize {
    d.doc().project().pages().count()
}

#[test]
fn opening_a_saved_project_is_clean_and_adds_no_pages() {
    let dir = tempfile::tempdir().unwrap();
    let (mut d, path) = project_with_a_strip(dir.path());
    let before = std::fs::read(&path).unwrap();
    d.app.open_path(&path);
    d.frame();
    d.frame();
    assert_eq!(page_count(&d), 1, "the page list is what was saved");
    assert_eq!(d.app.saved_state(), "Saved");
    // Closing and reopening again changes nothing either.
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::CloseProject);
    d.app.open_path(&path);
    d.frame();
    assert_eq!(page_count(&d), 1);
    assert_eq!(d.app.saved_state(), "Saved");
    assert_eq!(std::fs::read(&path).unwrap(), before, "file untouched");
}

#[test]
fn exporting_the_pdf_leaves_the_project_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let (mut d, path) = project_with_a_strip(dir.path());
    d.app.open_path(&path);
    d.frame();
    d.app.wb.exports.pdf_dir = Some(dir.path().to_path_buf());
    let pages = page_count(&d);
    assert!(d.app.export_pdf().is_some());
    d.frame();
    assert_eq!(page_count(&d), pages);
    assert_eq!(d.app.saved_state(), "Saved");
}

#[test]
fn a_successful_save_takes_away_an_earlier_save_error() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.app
        .message(super::Level::Error, "Could not save the project: disk full");
    assert!(d.app.save_to(&dir.path().join("a.kopercad")));
    assert!(
        d.app
            .messages()
            .iter()
            .filter(|m| m.text.starts_with("Could not save"))
            .all(|m| m.dismissed)
    );
}

#[test]
fn a_cabinet_made_in_the_cabinet_workspace_stays_there_and_its_page_is_told_apart() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d.app.switch_workspace(super::workspace::Workspace::Cabinet);
    d.app
        .perform(super::outline::tree::Act::NewCabinet { in_group: None });
    d.frame();
    d.frame();
    d.frame_with(vec![]);
    let enter = |d: &mut Drive| {
        d.frame_with(vec![egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        d.frame();
    };
    enter(&mut d);
    assert!(d.app.ol.cabinet_form.is_none(), "created");
    assert_eq!(
        d.app.workspace(),
        super::workspace::Workspace::Cabinet,
        "stays in the Cabinet"
    );
    let labels: Vec<String> = crate::page_labels(d.doc())
        .into_iter()
        .map(|l| l.1)
        .collect();
    assert_eq!(labels.len(), 2);
    assert_ne!(labels[0], labels[1], "two pages named 1 say where they are");
}

#[test]
fn a_refused_cabinet_name_says_which_character() {
    assert_eq!(super::outline::name_problem(""), "Give it a name");
    assert!(super::outline::name_problem("AHU-1").contains('-'));
    assert!(super::outline::name_problem("AHU-1").contains("not allowed"));
}
