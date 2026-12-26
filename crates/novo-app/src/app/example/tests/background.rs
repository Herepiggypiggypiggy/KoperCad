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
