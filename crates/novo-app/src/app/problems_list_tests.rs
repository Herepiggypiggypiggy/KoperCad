//! What the Problems list shows: its rows, wording, sizes and buttons.

use eframe::egui;
use novo_core::{DeviceTag, PageId, Pin, Placement, Point, SymbolRole};

use crate::actions::Action;
use crate::app::gate1_tests::Drive;
use crate::app::problem_groups::GroupBy;

struct Painted {
    texts: Vec<(String, egui::Rect)>,
    triangles: Vec<egui::Rect>,
    /// The fill of each triangle, in the same order.
    fills: Vec<egui::Color32>,
    filled: Vec<(egui::Rect, egui::Color32)>,
    copied: Option<String>,
}

impl Painted {
    fn has(&self, text: &str) -> bool {
        self.texts.iter().any(|(t, _)| t.contains(text))
    }

    fn rect(&self, text: &str) -> egui::Rect {
        self.texts
            .iter()
            .find(|(t, _)| t.contains(text))
            .unwrap_or_else(|| panic!("`{text}` is not drawn"))
            .1
    }

    fn count(&self, text: &str) -> usize {
        self.texts.iter().filter(|(t, _)| t.contains(text)).count()
    }
}

fn walk(shape: &egui::Shape, out: &mut Painted) {
    match shape {
        egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, out)),
        egui::Shape::Text(t) => out.texts.push((
            t.galley.text().to_owned(),
            t.galley.rect.translate(t.pos.to_vec2()),
        )),
        egui::Shape::Path(path) if path.points.len() == 3 && path.closed => {
            out.triangles.push(egui::Rect::from_points(&path.points));
            out.fills.push(path.fill);
        }
        egui::Shape::Rect(r) => out.filled.push((r.rect, r.fill)),
        _ => {}
    }
}

fn painted(d: &mut Drive, events: Vec<egui::Event>) -> Painted {
    let mut input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1366.0, 768.0),
        )),
        events,
        ..Default::default()
    };
    let app = &mut d.app;
    app.hand_input(&d.ctx, &mut input);
    let mut output = d.ctx.run_ui(input, |ui| app.show(ui));
    output.textures_delta.clear();
    let mut out = Painted {
        texts: Vec::new(),
        triangles: Vec::new(),
        fills: Vec::new(),
        filled: Vec::new(),
        copied: None,
    };
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out.copied = output
        .platform_output
        .commands
        .iter()
        .find_map(|c| match c {
            egui::OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        });
    out
}

fn settle(d: &mut Drive) -> Painted {
    for _ in 0..3 {
        painted(d, Vec::new());
    }
    painted(d, Vec::new())
}

fn press(d: &mut Drive, at: egui::Pos2, button: egui::PointerButton) -> Painted {
    let click = |pressed| egui::Event::PointerButton {
        pos: at,
        button,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    painted(d, vec![egui::Event::PointerMoved(at)]);
    painted(d, vec![click(true)]);
    painted(d, vec![click(false)])
}

fn new_project() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    settle(&mut d);
    open_list(&mut d);
    (dir, d)
}

fn open_list(d: &mut Drive) {
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "check.problems", None);
    settle(d);
}

/// `n` loose coils on `page`: each is one warning (not connected) and one info (no part).
fn coils(d: &mut Drive, page: PageId, names: std::ops::Range<usize>) {
    let doc = d.app.backend.document_mut().unwrap();
    doc.transact("coils", |tx| {
        for n in names {
            let k = tx.add_device(DeviceTag::product(format!("K{n}")), "")?;
            tx.place_symbol(
                page,
                "iec/coils/coil",
                Placement::at(Point::new(20.0 + 30.0 * n as f64, 60.0)),
                vec![Pin::new("A1", 0.0, 0.0), Pin::new("A2", 0.0, 10.0)],
                SymbolRole::Device {
                    device: k,
                    main: true,
                },
            )?;
        }
        Ok(())
    })
    .unwrap();
}

fn with_coils(n: usize) -> (tempfile::TempDir, Drive) {
    let (dir, mut d) = new_project();
    let page = d.app.current_page().unwrap();
    coils(&mut d, page, 1..n + 1);
    settle(&mut d);
    open_list(&mut d);
    (dir, d)
}

fn row(d: &Drive, text: &str) -> egui::Rect {
    d.app
        .learn_row_rect("issues.list", text)
        .unwrap_or_else(|| panic!("no row `{text}`"))
}

#[test]
fn an_empty_list_says_why_it_is_empty() {
    let (_dir, mut d) = new_project();
    assert!(settle(&mut d).has("No issues"));
    // The Cabinet's count with nothing left of it.
    d.app.wb.issue_ui.plate_only = Some(Vec::new());
    assert!(settle(&mut d).has("No issues"));
    d.app.wb.issue_ui.plate_only = None;

    let page = d.app.current_page().unwrap();
    coils(&mut d, page, 1..2);
    d.app.wb.issue_ui.filter = [false; 3];
    assert!(settle(&mut d).has("None shown. Turn a filter on."));
    d.app.wb.issue_ui.filter = [false, true, false];
    d.app.wb.issue_ui.search = "nothing like it".into();
    assert!(settle(&mut d).has("None match the search."));
    d.app.wb.issue_ui.search.clear();
    d.app.wb.issue_ui.this_page = true;
    let second = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("page", |tx| tx.add_page("2"))
        .unwrap()
        .0;
    d.app.show_page(second);
    assert!(settle(&mut d).has("None on this page."));
    d.app.wb.issue_ui.search = "nothing like it".into();
    assert!(settle(&mut d).has("None match the search."));
}

#[test]
fn the_tools_and_the_summary_appear_from_five_rows() {
    let (_dir, mut d) = with_coils(2);
    let shown = settle(&mut d);
    assert!(
        !shown.has("Copy list") && !shown.has("Project health"),
        "4 rows"
    );
    let page = d.app.current_page().unwrap();
    coils(&mut d, page, 3..4);
    d.app.wb.issue_ui.filter = [true, true, true];
    assert_eq!(d.app.listed_problems().0, 6);
    let shown = settle(&mut d);
    assert!(shown.has("Copy list") && shown.has("Project health"));
    // Five exactly: two coils and a junction.
    let (_dir2, mut five) = with_coils(2);
    let page = five.app.current_page().unwrap();
    five.app
        .backend
        .document_mut()
        .unwrap()
        .transact("junction", |tx| {
            tx.add_junction(page, Point::new(200.0, 100.0))
        })
        .unwrap();
    settle(&mut five);
    assert_eq!(five.app.listed_problems().0, 5);
    let shown = settle(&mut five);
    assert!(shown.has("Copy list") && shown.has("Project health"));
}

#[test]
fn the_search_box_the_grouping_box_and_the_rows_fit_their_panel() {
    let (_dir, mut d) = with_coils(3);
    let shown = settle(&mut d);
    let search = d.app.learn_anchor_rect("issues.search");
    assert!((85.0..170.0).contains(&search.width()), "{search:?}");
    let group = shown.rect("By severity");
    assert!(group.left() > search.right(), "beside the box: {group:?}");
    assert!((group.center().y - search.center().y).abs() < 4.0);
    assert!(shown.rect("This page").left() < search.right());

    // Each triangle is small, stands left of its row and the rows follow closely.
    let first = row(&d, "-K1: A1, A2 not connected");
    let second = row(&d, "-K2: A1, A2 not connected");
    assert!(second.top() - first.bottom() < 12.0, "{first:?} {second:?}");
    let triangle = shown
        .triangles
        .iter()
        .find(|t| {
            t.width() > 10.0
                && (t.center().y - first.top()).abs() < 20.0
                && t.right() < first.left()
        })
        .expect("a triangle beside the first row");
    assert!((14.0..16.5).contains(&triangle.width()), "{triangle:?}");
    assert!(
        first.left() - triangle.center().x < 30.0,
        "{triangle:?} {first:?}"
    );
}

#[test]
fn an_error_row_has_a_full_triangle_and_no_row_is_drawn_as_selected() {
    let (_dir, mut d) = with_coils(3);
    // A second -K1: an error.
    let page = d.app.current_page().unwrap();
    coils(&mut d, page, 1..2);
    d.app.wb.issue_ui.group = GroupBy::Kind;
    let shown = settle(&mut d);
    let selection = d.ctx.global_style().visuals.selection.bg_fill;
    let row_rect = row(&d, "is used by");
    let heading = shown.rect("(1)");
    for (rect, fill) in &shown.filled {
        let over_row = rect.contains(row_rect.center()) && rect.height() < 60.0;
        let over_heading = rect.contains(heading.center()) && rect.height() < 40.0;
        assert!(
            !((over_row || over_heading) && *fill == selection),
            "{rect:?}"
        );
    }
    let beside = |fill| {
        shown.triangles.iter().zip(&shown.fills).any(|(t, f)| {
            *f == fill
                && t.right() < row_rect.left()
                && (t.center().y - row_rect.top()).abs() < 20.0
        })
    };
    let error = novo_theme::Palette::of_ctx(&d.ctx).error;
    assert!(beside(error), "a triangle filled with the error colour");
}

#[test]
fn groups_have_one_heading_each_and_f8_opens_only_its_own() {
    let (_dir, mut d) = with_coils(3);
    d.app.wb.issue_ui.group = GroupBy::Kind;
    let (_, rows) = d.app.listed_problems();
    let mut headings: Vec<String> = rows.iter().map(|r| r.0.clone()).collect();
    headings.dedup();
    assert_eq!(headings.len(), 2, "{headings:?}");
    let shown = settle(&mut d);
    for heading in &headings {
        assert_eq!(shown.count(&format!("{heading} (3)")), 1, "{heading}");
    }
    // A third group of one, so that a count is that of its own group.
    let page = d.app.current_page().unwrap();
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("junction", |tx| {
            tx.add_junction(page, Point::new(200.0, 100.0))
        })
        .unwrap();
    let shown = settle(&mut d);
    for heading in &headings {
        assert_eq!(shown.count(&format!("{heading} (3)")), 1, "{heading}");
    }
    let (_, rows) = d.app.listed_problems();
    let mut headings: Vec<String> = rows.iter().map(|r| r.0.clone()).collect();
    headings.dedup();
    assert_eq!(headings.len(), 3, "{headings:?}");
    d.app
        .wb
        .issue_ui
        .folded
        .extend(headings.iter().map(|h| format!("Kind:{h}")));
    settle(&mut d);
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "check.next_problem", None);
    settle(&mut d);
    let folded = &d.app.wb.issue_ui.folded;
    assert!(!folded.contains(&format!("Kind:{}", headings[0])), "opened");
    assert!(
        folded.contains(&format!("Kind:{}", headings[1])),
        "left shut"
    );
}

#[test]
fn copy_list_copies_the_rows_and_says_how_many_for_a_few_seconds() {
    let (_dir, mut d) = with_coils(3);
    assert!(!d.app.wb.issue_ui.copy_asked, "nothing asked for yet");
    let button = settle(&mut d).rect("Copy list").center();
    let pressed = press(&mut d, button, egui::PointerButton::Primary);
    let table = pressed
        .copied
        .or_else(|| painted(&mut d, Vec::new()).copied)
        .expect("the button copies the list");
    assert_eq!(table.lines().count(), 7);
    assert!(settle(&mut d).has("Copied 6 rows of the Problems list"));
    let after = settle(&mut d);
    assert!(
        after.texts.iter().any(|(t, _)| t == "Copied"),
        "the button says so"
    );
    // Once the three seconds are over the button offers the list again.
    d.app.wb.issue_ui.copied_at =
        std::time::Instant::now().checked_sub(std::time::Duration::from_millis(3500));
    assert!(settle(&mut d).has("Copy list"));
    d.app.wb.issue_ui.search = "K1: A1".into();
    d.app.wb.issue_ui.copy_asked = true;
    let one = painted(&mut d, Vec::new());
    assert_eq!(one.copied.expect("copied").lines().count(), 2);
    assert!(settle(&mut d).has("Copied 1 row of the Problems list"));
}

#[test]
fn copy_all_shown_is_offered_when_there_is_a_row_of_either_kind() {
    let (_dir, mut d) = with_coils(1);
    let copy_all = |d: &mut Drive| {
        let under = settle(d);
        // The strip under the list, above the keys.
        let keys = under.rect("F8 next");
        press(
            d,
            egui::pos2(keys.center().x, keys.top() - 20.0),
            egui::PointerButton::Secondary,
        );
        let menu = settle(d);
        let at = menu.rect("Copy all shown").center();
        let copied = press(d, at, egui::PointerButton::Primary).copied;
        copied.or_else(|| painted(d, Vec::new()).copied)
    };
    assert_eq!(copy_all(&mut d).expect("drawing rows").lines().count(), 2);
    let (_dir2, mut empty) = with_coils(1);
    empty.app.wb.issue_ui.search = "nothing like it".into();
    assert_eq!(copy_all(&mut empty), None);
}

#[test]
fn enter_steps_only_from_the_search_box() {
    let (_dir, mut d) = with_coils(3);
    d.app.wb.issue_ui.search = "connected".into();
    settle(&mut d);
    d.key(egui::Key::Enter, egui::Modifiers::NONE);
    settle(&mut d);
    assert_eq!(d.app.wb.issue_ui.at, None);
}

#[test]
fn f8_says_whether_the_list_or_the_drawing_has_nothing() {
    let (_dir, mut d) = with_coils(1);
    let ctx = d.ctx.clone();
    d.app.wb.issue_ui.search = "nothing like it".into();
    d.app.run_command(&ctx, "check.next_problem", None);
    assert!(settle(&mut d).has("No problem in what the Problems list shows"));
}

#[test]
fn a_waived_cabinet_problem_is_not_listed_again() {
    let (_dir, mut d) = with_coils(1);
    d.app.wb.flags.store.replace_source(
        &novo_flags::Source::Layout,
        vec![novo_flags::FlagDraft {
            severity: novo_flags::Severity::Red,
            unchecked: false,
            source: novo_flags::Source::Layout,
            rule: "door".to_owned(),
            anchors: vec![novo_flags::Anchor::Project],
            title: "Door hits".to_owned(),
            detail: novo_flags::Detail::new(["it".to_owned()]),
            actions: Vec::new(),
            waiver_key: None,
            life: novo_flags::Life::Live,
        }],
    );
    let id = d.app.listed_flags()[0].id;
    d.app.wb.flags.store.waive(id);
    assert!(d.app.listed_flags().is_empty());
}

#[test]
fn ctrl_k_scrolls_preferences_to_the_section_for_three_frames() {
    let (_dir, mut d) = new_project();
    let ctx = d.ctx.clone();
    d.app
        .run_command(&ctx, "app.preferences", Some("Simulation"));
    let left = |d: &Drive| d.app.wb.shell.preferences_find.as_ref().map(|f| f.1);
    assert_eq!(left(&d), Some(3));
    painted(&mut d, Vec::new());
    assert_eq!(left(&d), Some(2));
    painted(&mut d, Vec::new());
    assert_eq!(left(&d), Some(1));
    painted(&mut d, Vec::new());
    assert_eq!(left(&d), None);
    for _ in 0..40 {
        painted(&mut d, Vec::new());
    }
    let shown = settle(&mut d);
    assert!(
        shown.rect("Reduce motion").bottom() < 768.0,
        "scrolled into view"
    );
}

#[test]
fn this_page_selects_every_object_of_the_problem_that_is_on_it() {
    let (_dir, mut d) = new_project();
    let first = d.app.current_page().unwrap();
    let second = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("page", |tx| tx.add_page("2"))
        .unwrap()
        .0;
    // One -K1 on page 1 and two on page 2.
    coils(&mut d, first, 1..2);
    coils(&mut d, second, 1..2);
    coils(&mut d, second, 1..2);
    d.app.show_page(second);
    d.app.wb.issue_ui.this_page = true;
    d.app.wb.issue_ui.filter = [true, false, false];
    settle(&mut d);
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "check.next_problem", None);
    let (page, here) = d.app.wb.jump.items.clone().expect("both are selected");
    assert_eq!((page, here.len()), (second, 2));
    assert!(
        here.iter()
            .all(|id| matches!(id, novo_core::AnyId::Symbol(_)))
    );
    assert_ne!(here[0], here[1]);
}

#[test]
fn a_problem_stands_on_the_page_it_is_looked_at() {
    let (_dir, mut d) = new_project();
    let first = d.app.current_page().unwrap();
    let second = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("page", |tx| tx.add_page("2"))
        .unwrap()
        .0;
    coils(&mut d, first, 1..2);
    coils(&mut d, second, 2..4);
    let project = d.app.backend.document().unwrap().project();
    let ids: Vec<novo_core::AnyId> = project
        .symbols()
        .map(|s| novo_core::AnyId::Symbol(s.id))
        .collect();
    let mut problem = novo_checks::Problem::new(
        novo_checks::ProblemKind::DuplicateTag,
        ids.clone(),
        "x".into(),
    );
    crate::app::checks::stand_on(project, &mut problem, second);
    assert_eq!(problem.at, [ids[1], ids[0], ids[2]]);
    assert_eq!(problem.page, Some(second));
}

#[test]
fn shift_f8_steps_back_one_row() {
    let (_dir, mut d) = with_coils(3);
    let ctx = d.ctx.clone();
    for command in ["check.next_problem", "check.next_problem"] {
        d.app.run_command(&ctx, command, None);
        settle(&mut d);
    }
    assert_eq!(d.app.wb.issue_ui.at, Some(1));
    d.app.run_command(&ctx, "check.previous_problem", None);
    settle(&mut d);
    assert_eq!(d.app.wb.issue_ui.at, Some(0));
}

/// -X1 with terminal 1, which has a part, on page 1 and terminals 5 and 6, which have none, on
/// page 2. Returns the two pages and the drawn symbol of each terminal.
fn strip_over_two_pages(d: &mut Drive) -> ([PageId; 2], Vec<novo_core::SymbolId>) {
    let first = d.app.current_page().unwrap();
    let doc = d.app.backend.document_mut().unwrap();
    doc.transact("strip", |tx| {
        let second = tx.add_page("2")?;
        let strip = tx.add_terminal_strip(DeviceTag::product("X1"))?;
        let part = tx.add_part("Acme", "T-1")?;
        let mut symbols = Vec::new();
        for (name, page, x) in [("1", first, 30.0), ("5", second, 30.0), ("6", second, 60.0)] {
            let t = tx.add_terminal(strip, name)?;
            if name == "1" {
                tx.update::<novo_core::Terminal>(t, |t| t.part = Some(part))?;
            }
            symbols.push(tx.place_symbol(
                page,
                "iec/terminals/terminal",
                Placement::at(Point::new(x, 60.0)),
                vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 10.0)],
                SymbolRole::Terminal { terminals: vec![t] },
            )?);
        }
        Ok(([first, second], symbols))
    })
    .unwrap()
    .0
}

#[test]
fn this_page_keeps_a_strip_note_on_the_page_it_is_read_on() {
    let (_dir, mut d) = new_project();
    let ([first, second], symbols) = strip_over_two_pages(&mut d);
    d.app.wb.issue_ui.this_page = true;
    for (page, symbol) in [(first, symbols[0]), (second, symbols[1])] {
        d.app.show_page(page);
        settle(&mut d);
        let (_, rows) = d.app.listed_problems();
        let (index, note) = rows
            .iter()
            .find(|r| r.2.message.contains("5, 6 have no part"))
            .map(|r| (r.1, r.2.message.clone()))
            .expect("listed on this page");
        d.app.go_problem(index);
        settle(&mut d);
        assert_eq!(d.app.current_page(), Some(page), "{note}");
        assert_eq!(d.app.wb.issue_ui.jumped.as_ref().map(|j| j.1), Some(symbol));
    }
}

#[test]
fn a_problem_with_only_a_wire_on_this_page_selects_the_wire() {
    let (_dir, mut d) = new_project();
    let first = d.app.current_page().unwrap();
    coils(&mut d, first, 1..2);
    let doc = d.app.backend.document_mut().unwrap();
    let (second, wire) = doc
        .transact("wire", |tx| {
            let second = tx.add_page("2")?;
            let a = tx.add_junction(second, Point::new(30.0, 60.0))?;
            let b = tx.add_junction(second, Point::new(90.0, 60.0))?;
            Ok((second, tx.connect(a, b)?))
        })
        .unwrap()
        .0;
    let symbol = doc.project().symbols().next().unwrap().id;
    let problem = novo_checks::Problem::new(
        novo_checks::ProblemKind::ThermalWithstand,
        vec![
            novo_core::AnyId::Symbol(symbol),
            novo_core::AnyId::Wire(wire),
        ],
        "x".into(),
    );
    let mut problem = problem;
    problem.page = Some(first);
    d.app.show_page(second);
    d.app.wb.issue_ui.this_page = true;
    settle(&mut d);
    d.app.go_to_problem(0, problem);
    assert_eq!(
        d.app.wb.jump.item,
        Some((second, novo_core::AnyId::Wire(wire)))
    );
    assert_eq!(d.app.wb.issue_ui.jumped, None);
    settle(&mut d);
    let view = d.app.canvas.schematic().expect("the drawing");
    assert_eq!(view.canvas.selection.len(), 1);
}

#[test]
fn f8_walks_the_rows_of_one_plate_when_only_that_is_shown() {
    let (_dir, mut d) = with_coils(1);
    d.app.wb.flags.store.replace_source(
        &novo_flags::Source::Layout,
        ["Door hits", "Duct full"]
            .map(|title| novo_flags::FlagDraft {
                severity: novo_flags::Severity::Red,
                unchecked: false,
                source: novo_flags::Source::Layout,
                rule: title.to_owned(),
                anchors: vec![novo_flags::Anchor::Project],
                title: title.to_owned(),
                detail: novo_flags::Detail::new(["it".to_owned()]),
                actions: Vec::new(),
                waiver_key: None,
                life: novo_flags::Life::Live,
            })
            .to_vec(),
    );
    let ids = d.app.listed_flags().iter().map(|f| f.id).collect();
    d.app.wb.issue_ui.plate_only = Some(ids);
    let ctx = d.ctx.clone();
    for at in [0, 1, 0] {
        d.app.run_command(&ctx, "check.next_problem", None);
        assert_eq!(d.app.wb.issue_ui.at, Some(at));
        assert_eq!(
            d.app.wb.issue_ui.flash, None,
            "no drawing problem is gone to"
        );
    }
}

#[test]
fn another_project_starts_with_the_whole_list() {
    let (_dir, mut d) = with_coils(1);
    d.app.wb.issue_ui.search = "K1".into();
    d.app.wb.issue_ui.this_page = true;
    d.app.wb.issue_ui.at = Some(0);
    d.app.new_project();
    settle(&mut d);
    assert_eq!(d.app.wb.issue_ui.search, "");
    assert!(!d.app.wb.issue_ui.this_page);
    assert_eq!(d.app.wb.issue_ui.at, None);
}

#[test]
fn a_row_opens_on_the_symbol_drawn_on_its_page() {
    let (_dir, mut d) = new_project();
    let first = d.app.current_page().unwrap();
    let doc = d.app.backend.document_mut().unwrap();
    let (second, main, contact) = doc
        .transact("relay", |tx| {
            let second = tx.add_page("2")?;
            let device = tx.add_device(DeviceTag::product("K1"), "")?;
            let mut place = |page, main| {
                tx.place_symbol(
                    page,
                    "iec/coils/coil",
                    Placement::at(Point::new(30.0, 60.0)),
                    vec![Pin::new("A1", 0.0, 0.0), Pin::new("A2", 0.0, 10.0)],
                    SymbolRole::Device { device, main },
                )
            };
            Ok((second, place(second, true)?, place(first, false)?))
        })
        .unwrap()
        .0;
    let mut problem = novo_checks::Problem::new(
        novo_checks::ProblemKind::DuplicateTag,
        vec![
            novo_core::AnyId::Symbol(main),
            novo_core::AnyId::Symbol(contact),
        ],
        "x".into(),
    );
    problem.page = Some(first);
    d.app.show_page(second);
    settle(&mut d);
    d.app.go_to_problem(0, problem);
    assert_eq!(d.app.wb.issue_ui.jumped.map(|j| j.1), Some(contact));
}

#[test]
fn f8_starts_again_after_one_plates_rows_and_names_an_empty_plate_as_narrowed() {
    let (_dir, mut d) = with_coils(3);
    let ctx = d.ctx.clone();
    let f8 = |d: &mut Drive| {
        d.app.run_command(&ctx, "check.next_problem", None);
        settle(d);
        d.app.wb.issue_ui.at
    };
    assert_eq!(f8(&mut d), Some(0));
    assert_eq!(f8(&mut d), Some(1));
    d.app.wb.issue_ui.plate_only = Some(Vec::new());
    assert_eq!(f8(&mut d), None);
    assert!(settle(&mut d).has("No problem in what the Problems list shows"));
    d.app.wb.issue_ui.plate_only = None;
    assert_eq!(f8(&mut d), Some(0), "not on to row 3");
}

#[test]
fn a_search_that_leaves_only_cabinet_rows_steps_to_them() {
    let (_dir, mut d) = with_coils(6);
    let draft = novo_flags::FlagDraft {
        severity: novo_flags::Severity::Red,
        unchecked: false,
        source: novo_flags::Source::Layout,
        rule: "door".to_owned(),
        anchors: vec![novo_flags::Anchor::Project],
        title: "Door hits".to_owned(),
        detail: novo_flags::Detail::new(["too hot".to_owned()]),
        actions: Vec::new(),
        waiver_key: None,
        life: novo_flags::Life::Live,
    };
    d.app
        .wb
        .flags
        .store
        .replace_source(&novo_flags::Source::Layout, vec![draft]);
    d.app.wb.issue_ui.search = "door".into();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "check.next_problem", None);
    let shown = settle(&mut d);
    assert!(!shown.has("No problem in what"), "{:?}", shown.texts);
}

#[test]
fn show_in_list_clears_the_search_that_hides_the_row() {
    let (_dir, mut d) = with_coils(6);
    d.app.wb.issue_ui.search = "nothing like it".into();
    d.app.wb.issue_ui.filter = [false; 3];
    d.app.show_in_problem_list(0);
    assert!(d.app.wb.issue_ui.search.is_empty());
    assert_eq!(d.app.wb.issue_ui.filter, [true; 3]);
    // A row the search already shows keeps it.
    d.app.wb.issue_ui.search = "K".into();
    d.app.show_in_problem_list(0);
    assert_eq!(d.app.wb.issue_ui.search, "K");
}

#[test]
fn a_repair_rests_before_the_next_one() {
    let (_dir, mut d) = new_project();
    assert!(d.app.repairs_rested());
    d.app.wb.issue_ui.repaired_at = Some(std::time::Instant::now());
    assert!(!d.app.repairs_rested());
    d.app.wb.issue_ui.repaired_at =
        std::time::Instant::now().checked_sub(std::time::Duration::from_secs(1));
    assert!(d.app.repairs_rested());
}
