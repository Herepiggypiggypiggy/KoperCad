//! Claims behind the TIN-213 lessons (tin213-numbering-schemes, tin213-wire-number-locks,
//! tin213-renumber-safely): every number, name and message the lessons quote is checked here against
//! the engine and the running app. `WRITE_FINISHED=1 cargo test -p novo-app --lib claims_tin213`
//! rewrites the `finished.json` files from the replayed drawing.
//!
//! Not clickable headless: the scheme list of the Wire numbering window (it has no accessible label),
//! so the scheme is chosen on the model and applied in one transaction exactly as `apply_numbering` does.
use super::verify_cables_tests::Lv;
use novo_numbering::{Mode, Plan, Reason, Scheme, SchemeKind, Scope};

fn starter() -> Lv {
    let mut lv = Lv::blank();
    lv.d.app.open_example();
    lv.frames(3);
    lv
}

fn numbers(lv: &Lv) -> Vec<String> {
    lv.project()
        .wires()
        .map(|w| w.number.clone().unwrap_or_default())
        .collect()
}

fn pick(lv: &mut Lv, pins: &str) {
    lv.d.app.solve_select(pins, false).unwrap();
    lv.frames(2);
}

fn run(lv: &mut Lv, command: &str, argument: Option<&str>) {
    let ctx = lv.d.ctx.clone();
    lv.d.app.run_command(&ctx, command, argument);
    lv.frames(2);
}

/// Applies `plan` and stores `scheme` in one transaction, as the window's Renumber button does.
fn apply(lv: &mut Lv, plan: &Plan, scheme: &Scheme) {
    let doc = lv.d.app.backend.document_mut().unwrap();
    doc.transact("Number wires", |tx| {
        plan.apply(tx)?;
        scheme.store(tx)?;
        Ok(())
    })
    .unwrap();
    lv.frames(2);
}

fn undo(lv: &mut Lv) {
    let ctx = lv.d.ctx.clone();
    lv.d.app.run(&ctx, crate::app::Action::Undo);
    lv.frames(2);
}

fn by_page() -> Scheme {
    Scheme::new(SchemeKind::ByPage)
}

fn page_ids(lv: &Lv) -> Vec<novo_core::PageId> {
    lv.project().pages().map(|p| p.id).collect()
}

fn keep_finished(id: &str, lv: &Lv) {
    if std::env::var_os("WRITE_FINISHED").is_some() {
        let path = format!(
            "{}/../../assets/lessons/{id}/finished.json",
            env!("CARGO_MANIFEST_DIR")
        );
        std::fs::write(path, lv.project().to_json()).unwrap();
    }
}

#[test]
fn the_schemes_lesson_quotes_the_starter_and_the_six_schemes() {
    let mut lv = starter();
    // "numbered 1, 2, 3 in reading order": the 19 nets carry 1 to 19.
    let plan = novo_numbering::plan(
        lv.project(),
        &Scheme::load(lv.project()),
        Mode::Fill,
        &Scope::Project,
    );
    assert_eq!(plan.groups.len(), 19);
    let mut have: Vec<u32> = plan
        .groups
        .iter()
        .map(|g| g.old[0].parse().unwrap())
        .collect();
    have.sort_unstable();
    assert_eq!(have, (1..=19).collect::<Vec<u32>>());
    // "19 numbers for 33 wires: wires joined at a terminal, junction or shared pin share one number."
    assert_eq!(lv.project().wires().count(), 33);
    assert_eq!(
        plan.scope_note(),
        "19 numbers for 33 wires: wires joined at a terminal, junction or shared pin share one number."
    );
    // The window opens by the palette and shows the tab "Numbers (19)".
    run(&mut lv, "wires.numbering", None);
    assert!(lv.d.app.wb.engineering.numbering.is_some());
    assert!(lv.has_label("Numbers (19)"));
    assert!(lv.has_label("Preview"));
    assert!(lv.has_label("Scheme and mode"));
    // The six schemes, in the order and with the samples the lesson quotes.
    let want = [
        ("Sequential", "1, 2, 3"),
        ("By page", "3.1, 3.2, 4.1"),
        ("By page and column", "3.4.1, 3.4.2, 3.5.1"),
        ("By potential", "L1.1, L2.1, PE"),
        ("By cable and core", "W1.1, W1.2, W2.1"),
        ("By function", "A2.1, A2.2, B1.1"),
    ];
    let have: Vec<(&str, String)> = SchemeKind::ALL
        .iter()
        .map(|k| (k.label(), Scheme::new(*k).sample()))
        .collect();
    assert_eq!(have.len(), want.len());
    for ((label, sample), (wl, ws)) in have.iter().zip(want) {
        assert_eq!((*label, sample.as_str()), (wl, ws));
    }
}

#[test]
fn by_page_previews_and_applies_as_one_undo_step() {
    let mut lv = starter();
    let before = numbers(&lv);
    let scheme = by_page();
    let plan = novo_numbering::plan(lv.project(), &scheme, Mode::Renumber, &Scope::Project);
    // The prediction: the first net of page 2 is 2.1, and 1 becomes 1.1, 14 becomes 2.1.
    let new = |old: &str| {
        plan.groups
            .iter()
            .find(|g| g.old == [old])
            .and_then(|g| g.new.clone())
            .unwrap()
    };
    assert_eq!((new("1").as_str(), new("14").as_str()), ("1.1", "2.1"));
    assert_eq!(
        plan.preview_summary(),
        "19 would be renumbered, 0 unchanged"
    );
    // Previewing changes nothing; applying numbers page 1 as 1.1 to 1.13 and page 2 as 2.1 to 2.6.
    assert_eq!(numbers(&lv), before);
    apply(&mut lv, &plan, &scheme);
    let mut have: Vec<String> = numbers(&lv);
    have.sort();
    have.dedup();
    let mut want: Vec<String> = (1..=13)
        .map(|n| format!("1.{n}"))
        .chain((1..=6).map(|n| format!("2.{n}")))
        .collect();
    want.sort();
    assert_eq!(have, want);
    assert_eq!(Scheme::load(lv.project()).kind, SchemeKind::ByPage);
    // One Undo gives the numbers and the old scheme back.
    undo(&mut lv);
    assert_eq!(numbers(&lv), before);
    assert_eq!(Scheme::load(lv.project()).kind, SchemeKind::Sequential);
    keep_finished("tin213-numbering-schemes", &lv);
}

#[test]
fn the_locks_lesson_quotes_the_typed_number_the_refusal_and_the_fill() {
    let mut lv = starter();
    // type-number: 105 on the wire after -F1, which carries 2.
    pick(&mut lv, "-F1:2~-K1:1");
    assert!(numbers(&lv).contains(&"2".to_owned()));
    run(&mut lv, "wires.set_number", Some("105"));
    assert_eq!(
        lv.last(),
        "Wire number 105 is fixed: numbering runs leave it alone"
    );
    // The window lists the net with an Unlock button (the label starts with the lock sign).
    run(&mut lv, "wires.numbering", None);
    assert!(lv.widgets().iter().any(|(l, _)| l.contains("Unlock")));
    lv.click_label("Close window");
    // The prediction: Renumber all keeps 105 (typed) and the wire that carried 3 becomes 2.
    let sequential = Scheme::load(lv.project());
    let plan = novo_numbering::plan(lv.project(), &sequential, Mode::Renumber, &Scope::Project);
    let group = |old: &str| plan.groups.iter().find(|g| g.old == [old]).unwrap();
    assert_eq!(group("105").new.as_deref(), Some("105"));
    assert_eq!(group("105").reason, Reason::Locked);
    assert_eq!(group("3").new.as_deref(), Some("2"));
    // Opening Renumber all applies nothing.
    let before = numbers(&lv);
    run(&mut lv, "wires.renumber", None);
    assert_eq!(numbers(&lv), before);
    assert!(lv.d.app.wb.engineering.numbering.is_some());
    lv.click_label("Close window");
    // refuse: 105 on the wire after -K1 is refused because another net has it.
    pick(&mut lv, "-K1:2~-F2:1");
    run(&mut lv, "wires.set_number", Some("105"));
    assert_eq!(lv.last(), "Wire number: 105 is already used on another net");
    assert_eq!(numbers(&lv), before);
    // clear: an empty number clears the net.
    run(&mut lv, "wires.set_number", Some(""));
    assert_eq!(lv.last(), "Wire number cleared");
    assert!(numbers(&lv).contains(&String::new()));
    // fill: only the empty net is numbered, with one above the highest number (106), not the freed 3.
    run(&mut lv, "wires.number", None);
    assert_eq!(lv.last(), "Wire numbers: 1 numbered, 18 unchanged");
    let have = numbers(&lv);
    assert!(have.contains(&"106".to_owned()) && have.contains(&"105".to_owned()));
    assert!(!have.contains(&"3".to_owned()));
    // unlock: the fixed number is released and stays as it is.
    pick(&mut lv, "-F1:2~-K1:1");
    run(&mut lv, "wires.unlock_number", None);
    assert_eq!(lv.last(), "Wire number unlocked");
    assert!(numbers(&lv).contains(&"105".to_owned()));
    keep_finished("tin213-wire-number-locks", &lv);
}

#[test]
fn the_renumber_lesson_quotes_the_page_scope_the_tags_and_the_terminals() {
    let mut lv = starter();
    run(&mut lv, "nav.next_page", None);
    // The lesson works on the Control circuit page: this page is the second one.
    let pages = page_ids(&lv);
    let before = numbers(&lv);
    let scheme = by_page();
    let plan = novo_numbering::plan(
        lv.project(),
        &scheme,
        Mode::Renumber,
        &Scope::Pages(vec![pages[1]]),
    );
    assert_eq!(
        plan.preview_summary(),
        "6 would be renumbered, 13 unchanged"
    );
    let pairs: Vec<(String, String)> = plan
        .groups
        .iter()
        .filter(|g| g.reason == Reason::Renumbered)
        .map(|g| (g.old[0].clone(), g.new.clone().unwrap()))
        .collect();
    let want: Vec<(String, String)> = (14..=19)
        .zip(1..=6)
        .map(|(o, n)| (o.to_string(), format!("2.{n}")))
        .collect();
    assert_eq!(pairs, want);
    apply(&mut lv, &plan, &scheme);
    // Page 1 still reads 1 to 13, page 2 reads 2.1 to 2.6.
    let after = numbers(&lv);
    let page_one: Vec<&String> = lv
        .project()
        .wires()
        .zip(&after)
        .filter(|(w, _)| w.page == pages[0])
        .map(|(_, n)| n)
        .collect();
    assert!(
        page_one
            .iter()
            .all(|n| n.parse::<u32>().is_ok_and(|n| n <= 13))
    );
    assert!(after.contains(&"2.1".to_owned()) && after.contains(&"2.6".to_owned()));
    undo(&mut lv);
    assert_eq!(numbers(&lv), before);
    assert_eq!(Scheme::load(lv.project()).kind, SchemeKind::Sequential);
    keep_finished("tin213-renumber-safely", &lv);

    // Tags: the preview lists -S0 to -S1 and -S1 to -S2; applying them leaves every wire number alone.
    let plan =
        novo_workflow::renumber::plan(lv.project(), &novo_workflow::renumber::Scope::Project);
    let names: Vec<(String, String)> = plan
        .iter()
        .map(|r| (r.old.to_string(), r.new.to_string()))
        .collect();
    assert_eq!(
        names,
        [
            ("=A1+CAB-S0".to_owned(), "=A1+CAB-S1".to_owned()),
            ("=A1+CAB-S1".to_owned(), "=A1+CAB-S2".to_owned()),
        ]
    );
    run(&mut lv, "edit.renumber", None);
    assert!(lv.d.app.wb.engineering.device_renumber.is_some());
    assert_eq!(numbers(&lv), before, "the preview changes nothing");
    lv.d.app.apply_device_renumber(&plan);
    lv.frames(2);
    assert_eq!(numbers(&lv), before, "wire numbers never follow tags");

    // Terminals: the open strip already counts, so the apply button reads Renumber 0.
    let mut lv = starter();
    run(&mut lv, "terminal.renumber", None);
    assert!(lv.has_label("Renumber terminals"));
    assert!(lv.has_label("Renumber 0"));
}
