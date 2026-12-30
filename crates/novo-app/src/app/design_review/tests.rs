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

/// One press on a button that had moved under the pointer threw the filed findings away.
#[test]
fn open_flawed_project_asks_before_it_drops_findings() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "help.design_review", None);
    d.ctx.enable_accesskit();
    for _ in 0..20 {
        d.frame();
    }
    let press = |d: &mut Drive, label: &str| {
        let app = &mut d.app;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1600.0, 900.0),
            )),
            ..Default::default()
        };
        let mut out = d.ctx.run_ui(input, |ui| app.show(ui));
        out.textures_delta.clear();
        let update = out.platform_output.accesskit_update.expect("accesskit");
        let r = update
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some(label))
            .and_then(|(_, n)| n.bounds())
            .unwrap_or_else(|| panic!("no {label}"));
        let pos = egui::pos2((r.x0 + r.x1) as f32 / 2.0, (r.y0 + r.y1) as f32 / 2.0);
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        d.frame_with(vec![egui::Event::PointerMoved(pos)]);
        d.frame_with(vec![button(true)]);
        d.frame_with(vec![button(false)]);
        for _ in 0..30 {
            d.frame();
        }
    };
    press(&mut d, "Open flawed project");
    let win = d.app.wb.engineering.design_review.as_mut().expect("window");
    win.subject = "-X1".into();
    win.add();
    d.frame();
    let rows = |d: &Drive| {
        d.app
            .wb
            .engineering
            .design_review
            .as_ref()
            .unwrap()
            .rows
            .len()
    };
    press(&mut d, "Open flawed project");
    assert_eq!(rows(&d), 1, "asked first");
    press(&mut d, "Keep them");
    assert_eq!(rows(&d), 1);
    press(&mut d, "Open flawed project");
    press(&mut d, "Drop them and open");
    assert_eq!(rows(&d), 0);
}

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

#[test]
fn use_selection_offers_the_cable_of_a_clicked_core() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "help.design_review", None);
    d.frame();
    let mut win = d.app.wb.engineering.design_review.take().expect("window");
    d.app.open_flawed_project(&mut win);
    d.frame();
    let project = d.doc().project();
    let (wire, page, tag) = project
        .wires()
        .find_map(|w| {
            let cable = project.cable(project.cable_of_wire(w.id)?)?;
            Some((w.id, w.page, cable.tag.to_string()))
        })
        .expect("the motor cable has a core on a wire");
    d.app.show_page(page);
    d.frame();
    let view = d.app.canvas.schematic().expect("a drawing");
    view.canvas.selection.apply(
        [novo_canvas::model::item_id(novo_core::AnyId::Wire(wire))],
        novo_canvas::SelectOp::Replace,
    );
    d.frame();
    assert_eq!(d.app.selected_review_subject(), Some(tag));
}

#[test]
fn use_selection_names_a_clicked_terminal_by_its_strip() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "help.design_review", None);
    d.frame();
    let mut win = d.app.wb.engineering.design_review.take().expect("window");
    d.app.open_flawed_project(&mut win);
    d.frame();
    let project = d.doc().project();
    let (symbol, page, tag) = project
        .symbols()
        .find_map(|s| {
            let novo_core::SymbolRole::Terminal { terminals } = &s.role else {
                return None;
            };
            let strip = project.terminal(*terminals.first()?)?.strip;
            Some((s.id, s.page, project.device(strip)?.tag.to_string()))
        })
        .expect("the example has terminals");
    d.app.show_page(page);
    d.frame();
    d.select(symbol);
    assert_eq!(d.app.selected_review_subject(), Some(tag));
}

/// CHW-16: the Koper thesis graded the flawed review project, which its own review step leaves
/// open, so five gates met on the learner's project read as 1 of 5.
#[test]
fn a_review_project_does_not_grade_the_learners_lesson() {
    use crate::app::lesson::verify_cables_tests::Lv;
    let mut lv = Lv::start("tin-capstone");
    let gates = |lv: &mut Lv| lv.d.app.learn_facts().gates;
    let project = |lv: &Lv| lv.d.doc().project().info().name.clone();
    let own = gates(&mut lv);
    assert_eq!(
        own.get("cabinet"),
        Some(&true),
        "the example's cabinet holds"
    );
    let mine = project(&lv);

    let mut win = ReviewWindow::default();
    lv.d.app.open_flawed_project(&mut win);
    for _ in 0..3000 {
        lv.frames(1);
        if project(&lv) != mine && lv.d.app.example_job.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_ne!(project(&lv), mine, "the review project opened");
    assert!(!lv.d.app.learn_on_own_project());
    assert_eq!(gates(&mut lv), own, "the review project was measured");
}

/// Saving the drawing and opening the file again is the normal way to work over several
/// sessions: the drawing still counts, and an example never does.
#[test]
fn a_saved_lesson_drawing_counts_when_reopened() {
    use crate::app::lesson::verify_cables_tests::Lv;
    let mut lv = Lv::start("tin-capstone");
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("mine.kcad");
    assert!(lv.d.app.name_and_save(&file));
    lv.d.app.open_live_demo_example();
    lv.frames(5);
    assert!(!lv.d.app.learn_on_own_project(), "an example counted");
    lv.d.app.open_path(&file);
    lv.frames(5);
    assert!(
        lv.d.app.learn_on_own_project(),
        "the saved drawing did not count"
    );
    assert_eq!(lv.d.app.learn_facts().gates.get("cabinet"), Some(&true));
}

#[test]
fn use_selection_takes_the_row_clicked_in_a_report() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "help.design_review", None);
    d.frame();
    let mut win = d.app.wb.engineering.design_review.take().expect("window");
    d.app.open_flawed_project(&mut win);
    d.frame();
    // An older selection on the drawing must not win over the row.
    let project = d.doc().project().clone();
    let mut devices = project
        .symbols()
        .filter_map(|s| Some((s.id, s.page, s.device()?)));
    let (older, page, older_device) = devices.next().expect("a device");
    let (_, _, other) = devices
        .find(|(_, _, device)| *device != older_device)
        .expect("a second device");
    let tag = project.device(other).unwrap().tag.to_string();
    d.app.show_page(page);
    d.frame();
    d.select(older);
    d.app.show_report("devices");
    d.frame();
    d.app.reports_view.picked = Some(novo_core::AnyId::Device(other));
    assert_eq!(d.app.selected_review_subject(), Some(tag));
}
