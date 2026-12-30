//! The example build on a worker thread: the window keeps answering and the project lands later.

use crate::app::example::door;
use crate::app::gate1_tests::Drive;

#[test]
fn a_background_example_leaves_the_open_project_alone_until_it_lands() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    assert!(d.app.document().is_none());
    d.app
        .start_example_job("Roller door", door::build_door_example, "Welcome");
    assert!(d.app.example_job.is_some());
    assert!(
        d.app.document().is_none(),
        "nothing opens before the build lands"
    );
    for _ in 0..600 {
        d.app.poll_example_job(&ctx);
        if d.app.example_job.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(d.app.example_job.is_none(), "the build never finished");
    let doc = d.doc();
    assert!(!doc.is_dirty());
    assert!(!doc.can_undo());
    assert!(doc.project().pages().count() > 1);
}

#[test]
fn an_add_on_example_builds_on_the_worker_in_the_real_app() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    crate::app::example::FORCE_BACKGROUND.with(|f| f.set(true));
    d.app
        .open_addon_built_in_background("Add-on example", door::build_door_example, "Welcome");
    crate::app::example::FORCE_BACKGROUND.with(|f| f.set(false));
    assert!(d.app.example_job.is_some());
    assert!(d.app.document().is_none(), "the window is not held up");
    for _ in 0..600 {
        d.app.poll_example_job(&ctx);
        if d.app.example_job.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let doc = d.doc();
    assert!(!doc.is_dirty(), "an add-on example starts as saved");
    assert!(!doc.can_undo());
}

/// Crane projects, pump stations and design review projects go this way: what the caller says
/// about the new project waits for it, and a build that fails leaves the old project open.
#[test]
fn a_generated_project_runs_its_follow_up_once_it_has_landed() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    let landed = std::rc::Rc::new(std::cell::Cell::new(false));
    let seen = landed.clone();
    crate::app::example::FORCE_BACKGROUND.with(|f| f.set(true));
    let started = d.app.open_built_then(
        "Generated",
        door::build_door_example,
        "Welcome",
        false,
        move |app| seen.set(app.document().is_some()),
    );
    crate::app::example::FORCE_BACKGROUND.with(|f| f.set(false));
    assert!(started);
    assert!(!landed.get(), "nothing has landed yet");
    for _ in 0..600 {
        d.app.poll_example_job(&ctx);
        if d.app.example_job.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(landed.get());
}

/// A kit build that fails or panics on the worker says so, leaves the open project as it was and
/// does not run what was meant to follow.
#[test]
fn a_failed_or_panicking_build_keeps_the_open_project_and_says_so() {
    type Build = fn(&mut novo_core::Document) -> novo_core::Result<novo_core::ChangeSet>;
    let fails: Build = |_| Err(novo_core::ModelError::InfoConflict);
    let panics: Build = |_| panic!("a builder bug");
    for (build, said) in [
        (fails, "no longer matches the project"),
        (panics, "the build stopped without an answer"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app
            .start_example_job("Roller door", door::build_door_example, "Welcome");
        land(&mut d, &ctx);
        let pages = d.doc().project().pages().count();

        let followed = std::rc::Rc::new(std::cell::Cell::new(false));
        let seen = followed.clone();
        crate::app::example::FORCE_BACKGROUND.with(|f| f.set(true));
        d.app
            .open_built_then("Generated", build, "Welcome", false, move |_| {
                seen.set(true)
            });
        crate::app::example::FORCE_BACKGROUND.with(|f| f.set(false));
        land(&mut d, &ctx);

        assert_eq!(d.doc().project().pages().count(), pages);
        assert!(!followed.get(), "nothing follows a build that did not land");
        let last = d.app.messages().last().expect("a message");
        assert!(
            last.text.starts_with("Could not draw Generated:") && last.text.contains(said),
            "{}",
            last.text
        );
    }
}

fn land(d: &mut Drive, ctx: &eframe::egui::Context) {
    for _ in 0..600 {
        d.app.poll_example_job(ctx);
        if d.app.example_job.is_none() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("the build never finished");
}
