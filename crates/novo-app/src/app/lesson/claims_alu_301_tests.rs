//! What the Aluminium safety calculation lessons (ALU-301) say, checked against the safety engine
//! and the stored function of the example they start from. Each lesson is replayed from its own
//! solve on a fresh app and every step must tick; then the numbers the text quotes are read from
//! the rating the window shows. Test code only.

use novo_checks::safety::{functions, rate};

use crate::app::gate1_tests::Drive;

fn replayed(id: &str) -> Drive {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::ZERO;
    let outcomes = d.replay_lesson(id);
    assert!(!outcomes.is_empty(), "{id}: the lesson did not start");
    for (step, outcome) in &outcomes {
        let seen = format!("{outcome:?}");
        assert!(seen == "Ticked" || seen == "Reading", "{id}/{step}: {seen}");
    }
    // Keep the temporary folder alive until the app is dropped.
    std::mem::forget(dir);
    d
}

#[test]
fn the_pl_calc_lesson_quotes_the_stop_function_and_its_numbers() {
    let d = replayed("alu301-pl-calc");
    let project = d.doc().project();
    let list = functions(project);
    let f = list
        .iter()
        .find(|f| f.name.contains("Motor stop"))
        .expect("the function the lesson names");
    // The numbers of the text: 21 120 operations a year, B10d 150 000, MTTFd 71 years.
    assert_eq!(f.nop(), 21_120.0);
    assert_eq!(f.avoidance, "P2", "step risk");
    let rating = rate(project, f);
    assert_eq!(rating.required.to_string(), "PL d", "S2 F1 P2 gives d");
    let sensor = &rating.blocks[0];
    let mttfd = sensor.result.as_ref().unwrap().mttfd_years;
    assert!((mttfd - 71.0).abs() < 0.1, "MTTFd {mttfd}");
    assert_eq!(sensor.result.as_ref().unwrap().pl.to_string(), "PL d");
    // The actuator is still category 1: PL c, and the function takes the lowest.
    let actuator = &rating.blocks[1];
    assert_eq!(actuator.result.as_ref().unwrap().pl.to_string(), "PL c");
    assert_eq!(rating.total.as_ref().unwrap().pl.to_string(), "PL c");
    assert_eq!(rating.met(), Some(false), "the closing step says NOT met");
    let b = &f.blocks[0];
    assert_eq!((b.category.as_str(), b.dc_percent, b.ccf), ("3", 90.0, 65));
}

#[test]
fn the_pl_calc_lesson_start_matches_what_the_first_steps_say() {
    // Before any step: category 1, DCavg 0 on the sensor, PL c on both blocks, and the risk graph
    // at P1 asks for c; P2 asks for d, so the starting function meets c and misses d.
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::app::Action::NewProject);
    d.frame();
    novo_examples::gallery::build_example(d.app.backend.document_mut().unwrap()).unwrap();
    let project = d.doc().project();
    let mut f = functions(project).remove(0);
    assert_eq!(
        (f.blocks[0].category.as_str(), f.blocks[0].dc_percent),
        ("1", 0.0)
    );
    assert_eq!(rate(project, &f).met(), Some(true), "met at P1");
    f.avoidance = "P2".into();
    let rating = rate(project, &f);
    assert_eq!(rating.met(), Some(false));
    assert_eq!(
        rating.blocks[0].result.as_ref().unwrap().pl.to_string(),
        "PL c"
    );
    // Category 3 with no diagnostics: the header shows PL below a.
    f.blocks[0].category = "3".into();
    let r = rate(project, &f).blocks[0].result.clone().unwrap();
    assert_eq!(r.pl.to_string(), "PL below a");
}
