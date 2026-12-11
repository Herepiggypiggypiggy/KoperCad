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
