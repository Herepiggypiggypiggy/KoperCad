//! What the KOP-408 lessons (Lifecycle and maintainability) say about the motor starter example,
//! checked against what the program gives: the cable's cores, the bill of materials after spare
//! terminals, the overload relay's setting range and what the checks say about a stronger motor.

use eframe::egui;
use novo_core::Value;
use novo_reports::query::{QValue, run};

use crate::actions::Action;
use crate::app::gate1_tests::Drive;

fn starter() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    (dir, d)
}

fn bom_quantity(d: &Drive, order_number: &str) -> i64 {
    let output = novo_reports::generate_all(d.app.backend.document().unwrap().project())
        .into_iter()
        .find(|r| r.report == "bom")
        .expect("bom report");
    let rows: Vec<Vec<String>> = output.sections.iter().flat_map(|s| s.text_rows()).collect();
    let row = rows
        .iter()
        .find(|r| r[3] == order_number)
        .unwrap_or_else(|| panic!("no bom row for {order_number}"));
    row[1].parse().unwrap()
}

/// kop408-spares-and-obsolescence: the motor cable has four cores and none is spare, and spare
/// terminals are lines on the bill of materials.
#[test]
fn the_spares_lesson_quotes_the_cable_and_the_bill_of_materials() {
    let (_dir, mut d) = starter();
    let result = run(
        d.app.backend.document().unwrap().project(),
        "SELECT tag, cores, unused_cores FROM cables ORDER BY tag",
    )
    .unwrap();
    let motor = result
        .rows
        .iter()
        .find(|r| matches!(&r[0], QValue::Text(t) if t.ends_with("W1")))
        .expect("the motor cable");
    assert_eq!(motor[1], QValue::Int(4), "four cores");
    assert_eq!(motor[2], QValue::Int(0), "none of them spare");

    let before = bom_quantity(&d, "3044076");
    d.app.wb.queued.push("view.terminals_drawer");
    d.frame();
    d.app.wb.queued.push("terminal.add_spares");
    d.frame();
    d.frame();
    let after = bom_quantity(&d, "3044076");
    assert!(
        after > before,
        "spare terminals are ordered: {before} then {after}"
    );
}

/// Every text on screen in one frame: what a learner can read.
fn on_screen(d: &mut Drive, size: egui::Vec2) -> Vec<(String, egui::Rect)> {
    for _ in 0..3 {
        d.frame_sized(size, Vec::new());
    }
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        ..Default::default()
    };
    let app = &mut d.app;
    let output = d.ctx.run_ui(input, |ui| app.show(ui));
    let mut texts = Vec::new();
    for clipped in &output.shapes {
        super::verify_outputs_tests::collect_text(&clipped.shape, &mut texts);
    }
    texts
}

/// kop408-retrofit: with 6.5 A typed into the motor, the Calculations window says the overload
/// relay is rated 5 A, the Inspector shows its setting range, and Issues shows nothing because
/// the lesson keeps the checks quiet, so the lesson must not send the learner there.
#[test]
fn the_retrofit_lesson_quotes_what_the_learner_sees_for_a_stronger_motor() {
    const FAULT: &str = "the load draws 6.5 A but the device is rated 5 A";
    let lesson = include_str!("../../../../../assets/lessons/kop408-retrofit/lesson.toml");
    assert_eq!(lesson.matches(FAULT).count(), 2, "both languages quote it");
    assert!(!lesson.contains("Issues now") && !lesson.contains("Issues meldt"));

    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.start_lesson("kop408-retrofit");
    for _ in 0..3 {
        d.frame();
    }
    let project = d.app.backend.document().unwrap().project();
    let device = |suffix: &str| {
        project
            .devices()
            .find(|dev| dev.tag.to_string().ends_with(suffix))
            .expect("in the example")
            .id
    };
    let (motor, relay) = (device("-M1"), device("-F2"));
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("new motor", |tx| {
            tx.set_property(motor, "flc_a", Some(Value::Float(6.5)))
        })
        .unwrap();
    d.frame();
    assert!(d.app.shown_problems().is_empty(), "Issues is quiet here");

    d.app.wb.queued.push("check.calculations");
    d.frame();
    // Tall enough that the whole Inspector is painted; a learner scrolls to the same rows.
    let size = egui::vec2(1920.0, 2400.0);
    // The relay's own section sits below the motor fuses, so the learner scrolls the window.
    let first = on_screen(&mut d, size);
    let over = first
        .iter()
        .find(|t| t.0.starts_with("=A1+CAB-F1 "))
        .expect("the fuses' section")
        .1
        .center();
    let mut texts: Vec<String> = Vec::new();
    for _ in 0..12 {
        texts.extend(on_screen(&mut d, size).into_iter().map(|t| t.0));
        d.frame_sized(
            size,
            vec![
                egui::Event::PointerMoved(over),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -200.0),
                    phase: egui::TouchPhase::Move,
                    modifiers: Default::default(),
                },
            ],
        );
    }
    assert!(texts.iter().any(|t| t == FAULT), "{texts:?}");
    assert!(
        texts.iter().any(|t| t.starts_with("=A1+CAB-F2 ")),
        "{texts:?}"
    );

    // The setting range the learner compares by hand is in the Inspector of -F2.
    d.app.wb.queued.push("check.calculations");
    d.app.solve_select("-F2", false).unwrap();
    let header = on_screen(&mut d, size)
        .into_iter()
        .find(|t| t.0 == "CALCULATION INPUTS")
        .expect("the section header")
        .1
        .center();
    for pressed in [true, false] {
        d.frame_sized(
            size,
            vec![
                egui::Event::PointerMoved(header),
                egui::Event::PointerButton {
                    pos: header,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
        );
    }
    // The Inspector shares its column with the lesson card, so the learner scrolls: collect
    // what comes into view while scrolling down over it.
    let mut texts: Vec<String> = Vec::new();
    for _ in 0..12 {
        texts.extend(on_screen(&mut d, size).into_iter().map(|t| t.0));
        d.frame_sized(
            size,
            vec![
                egui::Event::PointerMoved(header),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -40.0),
                    phase: egui::TouchPhase::Move,
                    modifiers: Default::default(),
                },
            ],
        );
    }
    for wanted in ["Relay setting min", "3.5", "Relay setting max", "5"] {
        assert!(texts.iter().any(|t| t == wanted), "{wanted}: {texts:?}");
    }
    let project = d.app.backend.document().unwrap().project();
    let part = project.device(relay).unwrap().parts[0];
    let max = match project.part(part).unwrap().properties.get("setting_max_a") {
        Some(Value::Float(v)) => *v,
        other => panic!("setting range max: {other:?}"),
    };
    assert!(max < 6.5, "the relay tops out at {max} A");
    assert!(
        novo_reports::issues::open(project)
            .iter()
            .all(|p| !p.message.contains("range")),
        "no check reads the range"
    );
}

/// A lesson that keeps the design checks quiet shows nothing in Issues, so any step of it that
/// names Issues or the next-problem key has to say the checks are quiet (LW-23).
#[test]
fn quiet_lessons_do_not_send_the_learner_to_an_empty_issues_list() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/lessons");
    let mut wrong = Vec::new();
    for entry in std::fs::read_dir(root).unwrap() {
        let folder = entry.unwrap().path();
        let Ok(lesson) = std::fs::read_to_string(folder.join("lesson.toml")) else {
            continue;
        };
        if lesson.lines().any(|line| line == "show_problems = true") {
            continue;
        }
        for step in lesson.split("\n[[step]]").skip(1) {
            let names_it = step.lines().any(|line| {
                !line.starts_with('#')
                    && (line.contains("Issues") || line.contains("check.next_problem"))
            });
            // The note on a recovered copy is in the Issues list whether checks are quiet or not.
            let recovered = step.contains("I have checked every page");
            if names_it && !recovered && !step.contains("quiet") {
                wrong.push((folder.clone(), step.lines().nth(1).unwrap_or("").to_owned()));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// kop408-design-for-fault-finding: the wire list repeats a number on the pieces of one net (both
/// sides of a terminal), and the numbering check still finds nothing wrong, so the lesson says one
/// number per net and does not call a shared number a trap.
#[test]
fn the_fault_finding_lesson_says_one_number_per_net_not_per_wire() {
    let lesson =
        include_str!("../../../../../assets/lessons/kop408-design-for-fault-finding/lesson.toml");
    assert!(lesson.contains("Every net has one number"));
    assert!(!lesson.contains("Every wire has one number"));
    assert!(lesson.contains("two different nets that share one"));

    let (_dir, d) = starter();
    let project = d.app.backend.document().unwrap().project();
    let mut count: std::collections::BTreeMap<String, usize> = Default::default();
    for w in project.wires() {
        if let Some(n) = w.number.clone().filter(|n| !n.is_empty()) {
            *count.entry(n).or_default() += 1;
        }
    }
    let repeated: Vec<&String> = count
        .iter()
        .filter(|(_, c)| **c > 1)
        .map(|(n, _)| n)
        .collect();
    assert!(
        repeated.len() >= 4,
        "several numbers sit on more than one wire: {count:?}"
    );
    let scheme = novo_numbering::Scheme::load(project);
    let conflicts = novo_numbering::check(project, &scheme);
    assert!(
        conflicts.iter().all(|c| !matches!(
            c.kind,
            novo_numbering::ConflictKind::Duplicate | novo_numbering::ConflictKind::Split
        )),
        "{conflicts:?}"
    );
}
