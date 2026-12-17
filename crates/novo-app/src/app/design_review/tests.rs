use super::*;

#[test]
fn findings_become_the_file_the_cli_reads() {
    let mut w = ReviewWindow {
        subject: " -K1 ".into(),
        kind: 2,
        text: "say \"hi\"".into(),
        ..ReviewWindow::default()
    };
    w.add();
    w.subject = "=A1-W1".into();
    w.add();
    assert_eq!(w.rows.len(), 2);
    let parsed = Findings::parse(&w.as_file()).expect("the copied text parses");
    assert_eq!(parsed.findings, w.rows);
    assert_eq!(parsed.findings[0].kind.as_deref(), Some("safety"));
    assert_eq!(parsed.findings[0].text, "say \"hi\"");
    assert_eq!(parsed.findings[1].kind.as_deref(), Some("safety"));
}

#[test]
fn a_finding_with_no_subject_is_not_added() {
    let mut w = ReviewWindow::default();
    w.add();
    assert!(w.rows.is_empty());
}

use crate::app::gate1_tests::Drive;

#[test]
fn grading_files_the_score_for_lessons_and_a_change_clears_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "help.design_review", None);
    d.frame();
    let mut win = d.app.wb.engineering.design_review.take().expect("window");
    d.app.open_flawed_project(&mut win);
    win.subject = "-X1".into();
    win.add();
    let list = defects::embedded("motor-starter").unwrap();
    let score = defects::grade(&list, &win.findings()).score();
    d.app
        .wb
        .engineering
        .review_scores
        .insert("motor-starter".into(), score);
    d.app.wb.engineering.design_review = Some(win);
    let facts = d.app.learn_facts();
    assert_eq!(facts.reviews.get("motor-starter"), Some(&score));

    // Reopening the project clears the findings and with them the score.
    let mut win = d.app.wb.engineering.design_review.take().expect("window");
    d.app.open_flawed_project(&mut win);
    assert!(win.rows.is_empty());
    let facts = d.app.learn_facts();
    assert_eq!(
        facts.reviews.get("motor-starter"),
        None,
        "a reopened review has no score"
    );
}

#[test]
fn the_window_opens_a_flawed_project_and_grades_findings_against_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "help.design_review", None);
    d.frame();
    let mut win = d
        .app
        .wb
        .engineering
        .design_review
        .take()
        .expect("the Design review command opens the window");
    win.pick = 0;
    d.app.open_flawed_project(&mut win);
    assert_eq!(win.reviewing.as_deref(), Some("motor-starter"));
    let project = d
        .app
        .backend
        .document()
        .expect("a project is open")
        .project();
    assert!(
        project.devices().any(|x| x.tag.to_string() == "=A1+CAB-H0"),
        "the stop button carries its planted wrong tag"
    );
    assert!(
        project
            .devices()
            .any(|x| x.tag.to_string() == "=A1+CAB-F1" && x.description.is_empty()),
        "the fuses lost their description"
    );
    assert!(
        project.wires().count() > 10,
        "the project is drawn, not empty"
    );
    for (subject, kind) in [
        ("=A1-W1", Some("calculation")),
        ("-X1", None),
        ("-K1", None),
    ] {
        win.subject = subject.into();
        win.kind = kind.map_or(0, |k| {
            1 + DefectKind::ALL.iter().position(|x| x.word() == k).unwrap()
        });
        win.add();
    }
    let list = defects::embedded("motor-starter").unwrap();
    let g = defects::grade(&list, &win.findings());
    assert_eq!(g.found, ["D1", "D2"]);
    assert_eq!(g.false_findings, [3]);
    d.app.wb.engineering.design_review = Some(win);
    // The window draws with a grade showing, in a frame.
    d.app.wb.engineering.design_review.as_mut().unwrap().grade = Some(g);
    for _ in 0..3 {
        d.frame();
    }
    assert!(d.app.wb.engineering.design_review.is_some());
    d.app.run_command(&ctx, "help.design_review", None);
    assert!(
        d.app.wb.engineering.design_review.is_none(),
        "the command toggles it"
    );
}
