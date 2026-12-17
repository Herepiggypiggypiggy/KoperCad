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
