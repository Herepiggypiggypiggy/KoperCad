//! A lesson on a shipped example starts when the example has been built on its worker thread
//! (the real app builds examples there; the other tests build on the calling thread, which is why
//! nothing caught that the landing project ended the lesson and no card ever showed).
use super::verify_cables_tests::Lv;

fn started_on_the_worker(id: &str) -> Lv {
    crate::app::example::FORCE_BACKGROUND.with(|f| f.set(true));
    let mut lv = Lv::start(id);
    assert!(
        lv.d.app.example_job.is_some(),
        "the example should build on the worker"
    );
    for _ in 0..1200 {
        if lv.d.app.example_job.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
        lv.frames(1);
    }
    lv.frames(3);
    crate::app::example::FORCE_BACKGROUND.with(|f| f.set(false));
    lv
}

#[test]
fn a_lesson_on_an_example_that_builds_in_the_background_still_runs_when_it_lands() {
    for id in ["safety-two-channel-estop", "tin201-clean-schematic"] {
        let lv = started_on_the_worker(id);
        assert!(
            lv.d.app.example_job.is_none(),
            "{id}: the example never landed"
        );
        let run = lv.d.app.learn.run.as_ref();
        assert!(
            run.is_some(),
            "{id}: the lesson ended when its example landed"
        );
        assert_ne!(lv.step(), "<end>", "{id}: no step to show a card for");
    }
}

fn motor(lv: &Lv, tag: &str) -> bool {
    lv.d.app
        .backend
        .document()
        .unwrap()
        .project()
        .devices()
        .any(|d| d.tag.to_string().ends_with(&format!("-{tag}")))
}

/// What the cut-over lesson has the learner do to the shared example.
fn rename_the_motor(lv: &mut Lv) {
    lv.d.app.edit_project("rename", |tx| {
        let device = tx
            .project()
            .devices()
            .find(|d| d.tag.to_string().ends_with("-M1"))
            .expect("the motor");
        let (id, mut tag) = (device.id, device.tag.clone());
        tag.product = vec!["M10".into()];
        tx.set_tag(id, tag)
    });
    assert!(motor(lv, "M10"));
}

fn land(lv: &mut Lv, id: &str) {
    for _ in 0..1200 {
        lv.frames(1);
        if lv.d.app.learn.running() == Some(id) && lv.d.app.example_job.is_none() {
            lv.frames(3);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("{id} never opened");
}

/// The retrofit walk (build 8): whatever a lesson before did to the shared motor starter, the next
/// lesson and a restart give a fresh example, built on the worker as the real app does.
#[test]
fn another_lesson_and_restart_start_from_a_fresh_example() {
    let mut lv = started_on_the_worker("alu-313-cut-over");
    crate::app::example::FORCE_BACKGROUND.with(|f| f.set(true));
    for next in [
        "alu-313-two-states",
        "alu-313-as-found",
        "alu-313-change-and-compare",
    ] {
        rename_the_motor(&mut lv);
        lv.d.app.start_lesson(next);
        land(&mut lv, next);
        assert!(
            motor(&lv, "M1") && !motor(&lv, "M10"),
            "{next}: the rename carried over"
        );
    }
    rename_the_motor(&mut lv);
    lv.d.app.learn_restart();
    for _ in 0..6 {
        lv.frames(1);
    }
    land(&mut lv, "alu-313-change-and-compare");
    crate::app::example::FORCE_BACKGROUND.with(|f| f.set(false));
    assert!(
        motor(&lv, "M1") && !motor(&lv, "M10"),
        "restart kept the rename"
    );
}

/// Walk B7-267: the live view of the drawing being left stops while the next
/// lesson's example builds, instead of running beside the build.
#[test]
fn the_live_view_stops_while_the_next_example_builds() {
    let mut lv = started_on_the_worker("tin201-clean-schematic");
    let ctx = lv.d.ctx.clone();
    lv.d.app.run_command(&ctx, "sim.live", None);
    lv.frames(2);
    assert!(lv.d.app.wb.live.on);
    crate::app::example::FORCE_BACKGROUND.with(|f| f.set(true));
    lv.d.app.start_lesson_now("safety-two-channel-estop");
    let building = lv.d.app.example_job.is_some();
    let live = lv.d.app.wb.live.on;
    crate::app::example::FORCE_BACKGROUND.with(|f| f.set(false));
    assert!(building, "the example should build on the worker");
    assert!(!live, "the live view kept running during the build");
}
