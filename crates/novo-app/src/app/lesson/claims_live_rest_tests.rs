//! What the lessons say about the live view at rest, checked against the real initial state: the
//! breakers start closed, a stop button (a break contact) starts closed, a start button starts open
//! and nothing runs. A lesson that says every switch starts open sends the learner to switch things
//! off by following its own text (walk findings of 17 December).

use crate::app::gate1_tests::Drive;

#[test]
fn the_live_view_starts_with_the_breaker_and_the_stop_button_closed() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.start_lesson("live-view");
    d.frame();
    d.frame();
    let ctx = d.ctx.clone();
    let op = |t: &str| -> novo_learn::lesson::SolveOp { serde_json::from_str(t).unwrap() };
    assert!(
        d.app
            .solve_op(&ctx, &op(r#"{"command": "sim.live"}"#))
            .unwrap()
            .is_ok()
    );
    d.frame();
    d.frame();
    let facts = d.app.learn_facts();
    let closed = |tag: &str| facts.live_closed.iter().any(|t| t.ends_with(tag));
    assert!(closed("-F1"), "the control breaker starts closed");
    assert!(closed("-S1"), "the stop button starts closed");
    assert!(!closed("-S2"), "the start button starts open");
    assert!(facts.live_coils.is_empty(), "nothing runs at rest");
}

/// Sentences that describe the plant at rest as having every switch open. They were true of an
/// older live view and are wrong now; a lesson that needs an open switch says which one.
#[test]
fn no_lesson_says_every_switch_starts_open() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/lessons");
    let phrases = [
        "every switch is open",
        "every switch starts open",
        "every switch open",
        "all switches are open",
        "all switches start open",
        "elke schakelaar open",
        "alle schakelaars open",
        "elke schakelaar staat open",
        "begint elke schakelaar open",
    ];
    let mut bad = Vec::new();
    for entry in std::fs::read_dir(&root).unwrap().flatten() {
        let file = entry.path().join("lesson.toml");
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        let lower = text.to_lowercase();
        for p in phrases {
            if lower.contains(p) {
                bad.push(format!("{}: \"{p}\"", entry.file_name().to_string_lossy()));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "these lessons describe the live view at rest wrongly (breakers and the stop button start closed): {bad:?}"
    );
}
