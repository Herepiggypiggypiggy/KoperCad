//! The Floor plan commands through the whole window.

use novo_checks::plan;
use novo_core::{Point, Value};
use novo_interop::underlay as bg;

use super::drawing_state;
use crate::actions::Action;
use crate::app::gate1_tests::Drive;
use eframe::egui;

fn drive() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    (dir, d)
}

fn number(d: &Drive, key: &str) -> Option<f64> {
    let page = d.app.current_page?;
    match d.doc().project().page(page)?.properties.get(key)? {
        Value::Float(v) => Some(*v),
        _ => None,
    }
}

#[test]
fn a_floor_plan_page_takes_points_and_puts_them_on_a_circuit() {
    let (_dir, mut d) = drive();
    let breaker = d.place("mcb", 80.0, 48.0);
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "draw.floor_plan", None);
    d.app.new_floor_plan_page();
    d.frame();
    d.frame();
    assert_eq!(number(&d, plan::KEY_SCALE), Some(50.0));
    let page = d.app.current_page.expect("page");
    assert_eq!(d.doc().project().page(page).unwrap().title, "Floor plan");

    let socket = d.place("socketpe", 120.0, 100.0);
    let lamp = d.place("light", 160.0, 100.0);
    let project = d.doc().project();
    let tag = |s| {
        let device = match project.symbol(s).unwrap().role {
            novo_core::SymbolRole::Device { device, .. } => device,
            _ => panic!("a point is a device"),
        };
        project.device(device).unwrap().tag.to_string()
    };
    assert_eq!((tag(socket), tag(lamp)), ("-XS1".into(), "-E1".into()));
    let circuit = plan::circuits(project)[0].device;
    assert_eq!(
        project.symbol(breaker).map(|s| &s.role),
        Some(&novo_core::SymbolRole::Device {
            device: circuit,
            main: true
        })
    );

    d.app.assign_points(&[socket, lamp], Some(circuit));
    d.frame();
    let c = &plan::circuits(d.doc().project())[0];
    assert_eq!((c.sockets, c.lights, c.switches), (1, 1, 0));
}

#[test]
fn a_drawing_under_a_plan_follows_the_plan_scale() {
    let (_dir, mut d) = drive();
    d.app.new_floor_plan_page();
    d.frame();
    let dxf = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../qa/fixtures/dxf/skipped-entities.dxf");
    assert!(d.app.import_dxf_background_from(&dxf));
    d.frame();
    assert_eq!(number(&d, bg::KEY_SCALE), Some(0.02), "1:50");
    d.app.set_floor_plan_scale(100.0);
    d.frame();
    assert_eq!(number(&d, plan::KEY_SCALE), Some(100.0));
    assert_eq!(number(&d, bg::KEY_SCALE), Some(0.01), "1:100");
}

#[test]
fn a_route_gives_the_circuit_a_length_and_the_breaker_is_told() {
    let (_dir, mut d) = drive();
    d.place("mcb", 80.0, 48.0);
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "draw.floor_plan", None);
    d.app.new_floor_plan_page();
    d.frame();
    d.frame();
    let board = d.place("distribution board", 40.0, 40.0);
    let socket = d.place("socketpe", 120.0, 100.0);
    let circuit = plan::circuits(d.doc().project())[0].device;
    d.app.assign_points(&[socket], Some(circuit));
    d.frame();
    assert_eq!(
        plan::unassigned(d.doc().project()),
        [],
        "a board is no point"
    );

    d.app.suggest_route();
    d.frame();
    let project = d.doc().project();
    let origin = |s| project.symbol(s).unwrap().placement.origin;
    let (a, b) = (origin(board), origin(socket));
    let run = plan::route::runs(project)[&circuit].clone();
    // 1:50, so a millimetre of paper is 0.05 m; 1.5 m at each end.
    let paper = (a.x - b.x).abs() + (a.y - b.y).abs();
    let farthest = run.farthest_m.expect("connected");
    assert!((farthest - (paper * 0.05 + 3.0)).abs() < 1e-9, "{run:?}");

    d.app.use_plan_lengths();
    d.frame();
    let stored = d.doc().project().device(circuit).unwrap().properties
        [plan::route::KEY_CIRCUIT_LENGTH]
        .clone();
    assert_eq!(stored, Value::Float((farthest * 10.0).round() / 10.0));

    // A second route drawn by hand adds to the cable to order, not the way there.
    d.app
        .add_route(&[b, novo_core::Point::new(b.x + 20.0, b.y)]);
    d.frame();
    let longer = plan::route::runs(d.doc().project())[&circuit].clone();
    assert!(
        (longer.total_m - run.total_m - 1.0).abs() < 1e-9,
        "{longer:?}"
    );
    assert_eq!(longer.farthest_m, run.farthest_m);
}

#[test]
fn a_breaker_lists_its_points_and_a_point_names_its_breaker() {
    let (_dir, mut d) = drive();
    d.place("mcb", 80.0, 48.0);
    d.app.new_floor_plan_page();
    d.frame();
    d.frame();
    let socket = d.place("socketpe", 120.0, 100.0);
    let lamp = d.place("light", 160.0, 100.0);
    let circuit = plan::circuits(d.doc().project())[0].device;
    d.app.assign_points(&[socket, lamp], Some(circuit));
    d.frame();

    let project = d.doc().project();
    let breaker = super::links::plan_links(project, circuit);
    let texts: Vec<&str> = breaker.feeds.iter().map(|l| l.text.as_str()).collect();
    assert!(texts[0].starts_with("E1, page"), "{texts:?}");
    assert!(texts[1].starts_with("XS1, page"), "{texts:?}");
    assert_eq!(breaker.cable, None, "no route drawn");

    let device = match project.symbol(socket).unwrap().role {
        novo_core::SymbolRole::Device { device, .. } => device,
        _ => panic!("a point is a device"),
    };
    let point = super::links::plan_links(project, device);
    assert!(point.fed_by[0].text.starts_with("F1"), "{point:?}");
    assert!(point.feeds.is_empty());

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("circuits.csv");
    d.app.save_circuit_list_to(&path);
    let text = std::fs::read_to_string(path).unwrap();
    let row = text.lines().nth(1).expect("a circuit row");
    assert!(row.starts_with("F1,"), "{row}");
    assert!(row.ends_with(",1,1,0,E1 XS1,,,,,"), "{row}");
}

#[test]
fn the_example_floor_plan_has_every_point_on_a_circuit_and_connected() {
    let (_dir, mut d) = drive();
    let pages = d.doc().project().pages_in_order().len();
    d.app.add_example_floor_plan();
    d.frame();
    d.frame();
    let project = d.doc().project();
    assert_eq!(project.pages_in_order().len(), pages + 2);
    assert_eq!(plan::unassigned(project), []);
    let circuits = plan::circuits(project);
    let counts: Vec<_> = circuits
        .iter()
        .map(|c| (c.sockets, c.lights, c.switches))
        .collect();
    assert_eq!(counts, [(3, 0, 0), (0, 3, 2), (2, 0, 0)]);
    let runs = plan::route::runs(project);
    for c in &circuits {
        let run = &runs[&c.device];
        assert_eq!(run.unreached, 0, "{}: {run:?}", c.tag);
        assert!(run.farthest_m.is_some());
    }

    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "edit.undo", None);
    d.frame();
    assert_eq!(d.doc().project().pages_in_order().len(), pages);
}

/// What the checks find worse than a note.
fn warnings(project: &novo_core::Project) -> Vec<String> {
    novo_checks::check(project)
        .into_iter()
        .filter(|p| p.severity != novo_checks::Severity::Info)
        .map(|p| format!("{p:?}"))
        .collect()
}

#[test]
fn a_circuit_added_from_the_plan_is_wired_and_can_be_named() {
    let (_dir, mut d) = drive();
    d.app.new_floor_plan_page();
    d.frame();
    d.app.add_circuit_breaker();
    d.frame();
    d.app.add_circuit_breaker();
    d.frame();
    let project = d.doc().project();
    let circuits = plan::circuits(project);
    let tags: Vec<&str> = circuits.iter().map(|c| c.tag.as_str()).collect();
    assert_eq!(tags, ["-F1", "-F2"]);
    assert!(circuits.iter().all(|c| c.name.is_empty()), "{circuits:?}");
    let boards = project.pages().filter(|p| p.title == "Board").count();
    assert_eq!(boards, 1);
    assert_eq!(warnings(project), Vec::<String>::new());
}

#[test]
fn the_exported_plan_carries_its_drawing() {
    let (_dir, mut d) = drive();
    d.app.add_example_floor_plan();
    d.frame();
    assert_eq!(warnings(d.doc().project()), Vec::<String>::new());
    let export = |d: &Drive| {
        novo_pdf::export_pdf(d.doc().project(), &novo_pdf::PdfOptions::default())
            .unwrap()
            .len()
    };
    let with_drawing = export(&d);
    let page = d.app.current_page.unwrap();
    let hidden = d.app.execute(novo_core::Command::SetProperty {
        target: page.into(),
        key: novo_interop::underlay::KEY_VISIBLE.into(),
        value: Some(Value::Bool(false)),
    });
    assert!(matches!(hidden, Some(Ok(_))));
    assert!(export(&d) < with_drawing, "hidden: not printed");
}

#[test]
fn the_cable_of_a_circuit_gives_a_voltage_drop_and_an_order() {
    use novo_checks::plan::cable;
    let (_dir, mut d) = drive();
    d.app.add_example_floor_plan();
    d.frame();
    let project = d.doc().project();
    let circuits = plan::circuits(project);
    let runs = plan::route::runs(project);
    let sockets = circuits[0].device;
    let fitted = cable::of(project, sockets, runs.get(&sockets));
    assert_eq!(
        (fitted.rated_a, fitted.section_mm2),
        (Some(16.0), Some(2.5))
    );
    // 2 x 16 A over the run at 2.5 mm², roughly 0.13 V a metre.
    let length = runs[&sockets].farthest_m.unwrap();
    let percent = fitted.drop_percent.unwrap();
    assert!(
        (percent - length * 0.115).abs() < 0.2,
        "{percent} over {length} m"
    );
    assert!(!fitted.drop_too_high());
    let sizes = cable::to_order(project, &runs);
    assert_eq!(sizes.len(), 2, "{sizes:?}");
    assert_eq!(sizes[0].0, 1.5);

    d.app.set_circuit_section(sockets, Some(4.0));
    d.frame();
    let project = d.doc().project();
    assert!(
        project.wires().any(|w| w.cross_section_mm2 == Some(4.0)),
        "the breaker's wires carry the size"
    );
}

#[test]
fn the_plan_says_what_to_look_at() {
    use novo_checks::plan::review;
    let (_dir, mut d) = drive();
    d.app.add_example_floor_plan();
    d.frame();
    assert_eq!(
        review::notes(d.doc().project()),
        [],
        "the example is in order"
    );
    let circuits = plan::circuits(d.doc().project());
    let sockets = circuits[0].device;
    // 16 A on 1.5 mm2 in conduit is too thin.
    d.app.set_circuit_section(sockets, Some(1.5));
    d.frame();
    let switches: Vec<_> = circuits[1]
        .points
        .iter()
        .copied()
        .filter(|&s| {
            let symbol = d.doc().project().symbol(s).expect("a point");
            symbol.symbol.0.contains("switch")
        })
        .collect();
    d.app.assign_points(&switches, None);
    d.frame();
    let texts: Vec<String> = review::notes(d.doc().project())
        .into_iter()
        .map(|n| n.text)
        .collect();
    assert_eq!(texts.len(), 2, "{texts:?}");
    assert!(
        texts[0].starts_with("F1: 16 A breaker on 1.5 mm², which carries 15 A"),
        "{texts:?}"
    );
    assert_eq!(texts[1], "F2: has lights but no switch");
}

#[test]
fn walls_are_drawn_and_a_corner_moves_with_what_meets_it() {
    use novo_checks::plan::{lines, route};
    let (_dir, mut d) = drive();
    d.app.new_floor_plan_page();
    d.frame();
    let at = Point::new;
    d.app
        .add_wall(&[at(40.0, 40.0), at(120.0, 40.0), at(120.0, 100.0)]);
    d.app.add_wall(&[at(120.0, 40.0), at(160.0, 40.0)]);
    d.frame();
    d.app.move_plan_corner(&[at(121.0, 41.0), at(120.0, 48.0)]);
    d.frame();
    let page = d.doc().project().page(d.app.current_page.unwrap()).unwrap();
    let walls = lines::walls(page);
    assert_eq!(walls[0][1], (120.0, 48.0));
    assert_eq!(walls[1][0], (120.0, 48.0), "walls that meet stay joined");
    assert!(route::routes(page).is_empty());
    // Nowhere near a corner: nothing changes.
    assert!(lines::move_corner(page, (80.0, 80.0), (90.0, 90.0)).is_empty());
}

#[test]
fn switches_and_lights_share_a_letter_and_the_plan_checks_it() {
    use novo_checks::plan::{review, switching};
    let (_dir, mut d) = drive();
    d.app.add_example_floor_plan();
    d.frame();
    // Start from a plan without letters; the example has its own.
    let lettered = plan::circuits(d.doc().project())[1].points.clone();
    for command in switching::unlink(d.doc().project(), &lettered) {
        assert!(matches!(d.app.execute(command), Some(Ok(_))));
    }
    d.frame();
    let project = d.doc().project();
    let points = plan::circuits(project)[1].points.clone();
    let of = |kind: switching::Kind| -> Vec<_> {
        points
            .iter()
            .copied()
            .filter(|&s| switching::kind(project.symbol(s).unwrap()) == Some(kind))
            .collect()
    };
    let lights = of(switching::Kind::Light);
    let switches = of(switching::Kind::Switch);
    assert!(
        lights.len() >= 2 && !switches.is_empty(),
        "{lights:?} {switches:?}"
    );
    let selected = [switches[0], lights[0]];
    assert!(switching::can_link(project, &selected));
    for command in switching::link(project, &selected) {
        assert!(matches!(d.app.execute(command), Some(Ok(_))));
    }
    d.frame();
    let project = d.doc().project();
    let letter = switching::group_of(project.symbol(lights[0]).unwrap());
    assert_eq!(letter, Some("a"));
    assert_eq!(
        switching::group_of(project.symbol(switches[0]).unwrap()),
        letter
    );
    // The other lights of the circuit have no letter yet.
    let texts: Vec<String> = review::notes(project).into_iter().map(|n| n.text).collect();
    assert!(
        texts.iter().any(|t| t.ends_with("no switch letter yet")),
        "{texts:?}"
    );
}

#[test]
fn a_drawn_room_has_a_name_an_area_and_its_points() {
    use novo_checks::plan::rooms;
    let (_dir, mut d) = drive();
    d.app.new_floor_plan_page();
    d.frame();
    let at = Point::new;
    d.app.add_room(&[
        at(40.0, 40.0),
        at(120.0, 40.0),
        at(120.0, 100.0),
        at(40.0, 100.0),
    ]);
    d.frame();
    let all = rooms::summaries(d.doc().project());
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].name, "Room 1");
    // 80 x 60 mm at 1:50 is 4 x 3 m.
    assert!((all[0].area_m2 - 12.0).abs() < 1e-9, "{all:?}");
    d.app
        .edit_rooms("Name room", |r| r[0].name = "Kitchen".into());
    d.app
        .move_plan_corner(&[at(120.0, 100.0), at(120.0, 120.0)]);
    d.frame();
    let all = rooms::summaries(d.doc().project());
    assert_eq!(all[0].name, "Kitchen");
    assert!(all[0].area_m2 > 12.0, "the moved corner counts");
}

#[test]
fn the_example_has_its_rooms_and_switching() {
    use novo_checks::plan::{review, rooms};
    let (_dir, mut d) = drive();
    d.app.add_example_floor_plan();
    d.frame();
    let project = d.doc().project();
    let all = rooms::summaries(project);
    let found: Vec<(&str, f64, usize, usize, usize)> = all
        .iter()
        .map(|r| (r.name.as_str(), r.area_m2, r.sockets, r.lights, r.switches))
        .collect();
    assert_eq!(found.len(), 3, "{found:?}");
    assert!((found[0].1 - 42.0).abs() < 1e-9, "{found:?}");
    assert_eq!((found[0].2, found[0].3, found[0].4), (3, 3, 2), "{found:?}");
    assert_eq!((found[1].2, found[2].2), (2, 0), "{found:?}");
    assert_eq!(review::notes(project), []);
    let csv = super::list::room_list(project);
    assert!(csv.lines().any(|l| l.contains("Kitchen,12.0,")), "{csv}");
}

#[test]
fn a_bath_marks_what_may_not_stand_around_it() {
    use novo_checks::plan::{review, switching};
    let (_dir, mut d) = drive();
    d.app.add_example_floor_plan();
    d.frame();
    let at = Point::new;
    // Around the double socket at (28, 96) in the living room.
    d.app.add_tray(&[at(16.0, 100.0), at(50.0, 120.0)]);
    d.frame();
    let texts = |d: &Drive| -> Vec<String> {
        review::notes(d.doc().project())
            .into_iter()
            .map(|n| n.text)
            .collect()
    };
    let notes = texts(&d);
    assert!(
        notes
            .iter()
            .any(|t| t.starts_with("XS1: no socket outlet in zone 2") && t.contains("PELV")),
        "{notes:?}"
    );
    assert!(
        notes
            .iter()
            .any(|t| t.starts_with("F1: feeds a bathroom without an RCD")),
        "{notes:?}"
    );
    // A bath over the socket itself puts it in zone 1.
    d.app.add_tray(&[at(16.0, 80.0), at(50.0, 110.0)]);
    d.frame();
    let notes = texts(&d);
    assert!(
        notes
            .iter()
            .any(|t| t.starts_with("XS1: no socket outlet in zone 1")
                && t.contains("PELV")
                && t.contains("60 V DC")),
        "{notes:?}"
    );
    // Mounted above the zones it is no longer marked.
    let first = plan::circuits(d.doc().project())[0].points.clone();
    for command in switching::set_height(&first, Some(2300.0)) {
        assert!(matches!(d.app.execute(command), Some(Ok(_))));
    }
    d.frame();
    let notes = texts(&d);
    assert!(
        !notes
            .iter()
            .any(|t| t.contains("no socket outlet in zone") && t.starts_with("XS1")),
        "{notes:?}"
    );
}

#[test]
fn the_materials_list_counts_per_room_and_orders_cable() {
    let (_dir, mut d) = drive();
    d.app.add_example_floor_plan();
    d.frame();
    let csv = super::list::materials_list(d.doc().project());
    let has = |start: &str| csv.lines().any(|l| l.starts_with(start));
    assert!(has("Living room,Flush box (estimate),5,pieces"), "{csv}");
    assert!(has("Kitchen,Flush box (estimate),2,pieces"), "{csv}");
    assert!(csv.contains("All rooms,Cable 2.5 mm² (estimate),"), "{csv}");
    assert!(!csv.contains("Not in a room"), "{csv}");
}

#[test]
fn a_measured_length_sets_the_drawing_scale() {
    let (_dir, mut d) = drive();
    d.app.add_example_floor_plan();
    d.frame();
    let page = d.app.current_page.unwrap();
    let placement = |d: &Drive| {
        let props = &d.doc().project().page(page).unwrap().properties;
        crate::app::background_panel::Placement::of(props)
    };
    let before = placement(&d);
    // The living room is 120 mm of paper, 6 m at 1:50; say it is 3 m.
    let clicks = [Point::new(14.0, 14.0), Point::new(134.0, 14.0)];
    let then = drawing_state(d.doc().project().page(page).unwrap());
    d.app.wb.floor_plan_measure = Some((page, clicks, then));
    d.app.set_drawing_distance(3.0);
    d.frame();
    let after = placement(&d);
    assert!((after.percent - before.percent / 2.0).abs() < 1e-9);
    // The first click has not moved.
    assert!((after.dx - (14.0 - 0.5 * (14.0 - before.dx))).abs() < 1e-9);
    assert!(d.app.wb.floor_plan_measure.is_none());
}

#[test]
fn the_drawn_zones_are_the_checked_zones() {
    use novo_canvas::model as canvas;
    use novo_checks::plan::wet;
    assert_eq!(f64::from(canvas::WET_ZONE_2_MM), wet::ZONE_2_MM);
    assert_eq!(f64::from(canvas::WET_OPEN_SHOWER_MM), wet::OPEN_SHOWER_MM);
}

#[test]
fn a_breaker_without_a_rating_is_not_said_to_have_no_rcd() {
    use novo_checks::plan::{review, wet};
    let (_dir, mut d) = drive();
    d.app.add_example_floor_plan();
    d.frame();
    let at = Point::new;
    d.app.add_tray(&[at(16.0, 100.0), at(50.0, 120.0)]);
    d.frame();
    let texts = |d: &Drive| -> Vec<String> {
        review::notes(d.doc().project())
            .into_iter()
            .map(|n| n.text)
            .filter(|t| t.contains("bathroom"))
            .collect()
    };
    let breaker = plan::circuits(d.doc().project())[0].device;
    let set = |d: &mut Drive, key: &str, value: Option<Value>| {
        let command = novo_core::Command::SetProperty {
            target: breaker.into(),
            key: key.into(),
            value,
        };
        assert!(matches!(d.app.execute(command), Some(Ok(_))));
        d.frame();
    };
    set(&mut d, "rated_current_a", None);
    let notes = texts(&d);
    assert!(
        notes
            .iter()
            .any(|t| t.starts_with("F1: ") && t.contains("could not run")),
        "{notes:?}"
    );
    assert!(
        !notes
            .iter()
            .any(|t| t.starts_with("F1: ") && t.contains("without"))
    );
    // An RCBO says its own residual current, rating or not.
    set(&mut d, "rcd_ma", Some(Value::Float(30.0)));
    let notes = texts(&d);
    assert!(!notes.iter().any(|t| t.starts_with("F1: ")), "{notes:?}");
    assert!(
        wet::problems(d.doc().project())
            .iter()
            .all(|p| !p.0.starts_with("F1: "))
    );
}

#[test]
fn the_materials_list_tells_apart_rooms_and_names_unsized_cable() {
    use novo_checks::plan::{cable, materials};
    let (_dir, mut d) = drive();
    d.app.add_example_floor_plan();
    d.frame();
    let project = d.doc().project();
    let circuits = plan::circuits(project);
    let rows = materials::list(project);
    assert!(
        !rows
            .iter()
            .any(|l| l.item.starts_with("Cable, size not chosen"))
    );
    for c in &circuits {
        let command = novo_core::Command::SetProperty {
            target: c.device.into(),
            key: cable::KEY_SECTION.into(),
            value: None,
        };
        assert!(matches!(d.app.execute(command), Some(Ok(_))));
    }
    d.frame();
    let rows = materials::list(d.doc().project());
    let loose = rows
        .iter()
        .find(|l| l.item == "Cable, size not chosen (estimate)");
    assert!(loose.is_some_and(|l| l.quantity > 0.0), "{rows:?}");
    assert!(!rows.iter().any(|l| l.item.contains("mm²")), "{rows:?}");
}

#[test]
fn an_extra_low_voltage_circuit_is_not_sent_looking_for_an_rcd() {
    use novo_checks::plan::wet;
    use novo_core::{PotentialKind, Wire};
    let (_dir, mut d) = drive();
    d.app.add_example_floor_plan();
    d.frame();
    let at = Point::new;
    d.app.add_tray(&[at(16.0, 100.0), at(50.0, 120.0)]);
    d.frame();
    let breaker = plan::circuits(d.doc().project())[0].device;
    let about_f1 = |d: &Drive| {
        wet::problems(d.doc().project())
            .into_iter()
            .filter(|p| p.0.starts_with("F1: "))
            .count()
    };
    assert_eq!(about_f1(&d), 1);
    // The same circuit fed with 24 V DC.
    let doc = d.app.backend.document_mut().unwrap();
    doc.transact("24 V", |tx| {
        let v24 = tx.add_potential("24V", PotentialKind::DcPositive)?;
        let project = tx.project();
        let wires: Vec<_> = project
            .symbols_of_device(breaker)
            .into_iter()
            .flat_map(|s| (0..s.pins.len() as u16).map(move |p| novo_core::Endpoint::pin(s.id, p)))
            .flat_map(|end| project.wires_at(end).collect::<Vec<_>>())
            .collect();
        assert!(!wires.is_empty());
        for wire in wires {
            tx.update::<Wire>(wire, |w| w.potential = Some(v24))?;
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(about_f1(&d), 0);
    // 220 V DC is no SELV or PELV.
    let doc = d.app.backend.document_mut().unwrap();
    doc.transact("220 V", |tx| {
        let ids: Vec<_> = tx.project().potentials().map(|p| p.id).collect();
        for id in ids {
            tx.update::<novo_core::Potential>(id, |p| {
                if p.kind == PotentialKind::DcPositive {
                    p.voltage = Some(220.0);
                }
            })?;
        }
        Ok(())
    })
    .unwrap();
    let notes = wet::problems(d.doc().project());
    assert!(
        notes
            .iter()
            .any(|p| p.0.starts_with("F1: ") && p.0.contains("120 V DC")),
        "{notes:?}"
    );
}

#[test]
fn the_example_stands_where_it_was_drawn() {
    use novo_checks::plan::{rooms, switching};
    let (_dir, mut d) = drive();
    d.app.add_example_floor_plan();
    d.frame();
    let project = d.doc().project();
    let areas: Vec<(String, f64)> = rooms::summaries(project)
        .into_iter()
        .map(|r| (r.name, r.area_m2))
        .collect();
    let named = |n: &str, a: f64| (n.to_owned(), a);
    assert_eq!(
        areas,
        [
            named("Living room", 42.0),
            named("Kitchen", 12.0),
            named("Hall", 16.0)
        ]
    );
    let page = d.app.current_page.unwrap();
    let outlines: Vec<Vec<(f64, f64)>> = rooms::rooms(project.page(page).unwrap())
        .into_iter()
        .map(|r| r.points)
        .collect();
    assert_eq!(
        outlines[2],
        [(134.0, 74.0), (214.0, 74.0), (214.0, 154.0), (134.0, 154.0)]
    );
    let mut points: Vec<(i64, i64, String)> = plan::points(project, Some(page))
        .map(|s| {
            let at = s.placement.origin;
            let letter = switching::group_of(s).unwrap_or("").to_owned();
            (at.x as i64, at.y as i64, letter)
        })
        .collect();
    points.sort();
    let want = [
        (28, 96, ""),
        (48, 56, "a"),
        (52, 96, ""),
        (68, 44, "a"),
        (80, 96, ""),
        (104, 60, "b"),
        (120, 36, "b"),
        (120, 76, "b"),
        (196, 36, ""),
        (196, 60, ""),
    ]
    .map(|(x, y, l)| (x, y, l.to_owned()));
    assert_eq!(points, want);
}

/// What the window shows: label or value, rectangle and number of each widget.
fn widgets(d: &mut Drive) -> Vec<(String, egui::Rect, Option<f64>)> {
    d.ctx.enable_accesskit();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1600.0, 900.0),
        )),
        ..Default::default()
    };
    let app = &mut d.app;
    let mut out = d.ctx.run_ui(input, |ui| app.show(ui));
    out.textures_delta.clear();
    let update = out.platform_output.accesskit_update.expect("accesskit");
    update
        .nodes
        .iter()
        .filter_map(|(_, n)| {
            let b = n.bounds()?;
            let rect = egui::Rect::from_min_max(
                egui::pos2(b.x0 as f32, b.y0 as f32),
                egui::pos2(b.x1 as f32, b.y1 as f32),
            );
            let text = n.label().or_else(|| n.value()).unwrap_or_default();
            Some((text.to_owned(), rect, n.numeric_value()))
        })
        .collect()
}

fn shows(d: &mut Drive, text: &str) -> bool {
    widgets(d).iter().any(|w| w.0.starts_with(text))
}

const ASKS: &str = "Real distance between the two clicks";

/// The example, with the floor plan panel open on its plan page.
fn example_with_panel() -> (tempfile::TempDir, Drive) {
    let (dir, mut d) = drive();
    d.app.add_example_floor_plan();
    d.app.wb.floor_plan = true;
    for _ in 0..3 {
        d.frame();
    }
    (dir, d)
}

/// The number field on the row that asks for the real distance.
fn distance_field(d: &mut Drive) -> (egui::Rect, f64) {
    let all = widgets(d);
    let row = all.iter().find(|w| w.0.starts_with(ASKS)).expect("row").1;
    all.iter()
        .filter(|w| w.2.is_some() && w.1.center().y > row.min.y - 6.0)
        .map(|w| (w.1, w.2.unwrap()))
        .min_by(|a, b| {
            let from_row = |r: &egui::Rect| (r.center().y - row.center().y).abs();
            from_row(&a.0).total_cmp(&from_row(&b.0))
        })
        .expect("field")
}

fn measure(d: &mut Drive, a: (f64, f64), b: (f64, f64)) {
    let page = d.app.current_page.unwrap();
    let clicks = [Point::new(a.0, a.1), Point::new(b.0, b.1)];
    let then = drawing_state(d.doc().project().page(page).unwrap());
    d.app.wb.floor_plan_measure = Some((page, clicks, then));
    d.frame();
    d.frame();
}

fn percent(d: &Drive) -> f64 {
    let page = d.app.current_page.unwrap();
    let props = &d.doc().project().page(page).unwrap().properties;
    crate::app::background_panel::Placement::of(props).percent
}

/// Types into the distance field as a person does.
fn type_distance(d: &mut Drive, text: &str) {
    let at = distance_field(d).0.center();
    let none = egui::Modifiers::NONE;
    d.frame_with(vec![egui::Event::PointerMoved(at)]);
    for pressed in [true, false] {
        d.frame_with(vec![egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: none,
        }]);
    }
    d.frame();
    d.key(egui::Key::A, egui::Modifiers::CTRL);
    d.frame_with(vec![egui::Event::Text(text.to_owned())]);
    d.key(egui::Key::Enter, none);
    d.frame();
    d.frame();
}

#[test]
fn the_distance_is_asked_on_the_measured_page_only_and_starts_empty() {
    let (_dir, mut d) = example_with_panel();
    assert!(!shows(&mut d, ASKS));
    let plan_page = d.app.current_page.unwrap();
    measure(&mut d, (14.0, 14.0), (134.0, 14.0));
    assert!(shows(&mut d, ASKS));
    let (rect, value) = distance_field(&mut d);
    assert_eq!(value, 0.0);
    assert!(rect.width() < 100.0, "{rect:?}");
    // Another plan page does not ask.
    d.app.new_floor_plan_page();
    d.frame();
    d.frame();
    assert_ne!(d.app.current_page, Some(plan_page));
    assert!(!shows(&mut d, ASKS));
}

#[test]
fn a_typed_distance_scales_the_drawing() {
    // 120 mm of paper at 1:50 is 6 m.
    for (typed, metres) in [("0.5", 0.5), ("1.23", 1.23)] {
        let (_dir, mut d) = example_with_panel();
        let before = percent(&d);
        measure(&mut d, (14.0, 14.0), (134.0, 14.0));
        type_distance(&mut d, typed);
        let want = before * metres / 6.0;
        assert!(
            (percent(&d) - want).abs() < 1e-9,
            "{typed}: {}",
            percent(&d)
        );
        assert!(!shows(&mut d, ASKS));
    }
    // Nothing typed but zero: the question stays.
    let (_dir, mut d) = example_with_panel();
    measure(&mut d, (14.0, 14.0), (134.0, 14.0));
    type_distance(&mut d, "0");
    assert!(shows(&mut d, ASKS));
}

#[test]
fn no_distance_or_no_length_leaves_the_drawing_as_it_is() {
    let (_dir, mut d) = example_with_panel();
    let before = percent(&d);
    for (a, b, metres) in [
        ((14.0, 14.0), (134.0, 14.0), 0.0),
        ((14.0, 14.0), (134.0, 14.0), -1.0),
        ((14.0, 14.0), (14.0, 14.0), 3.0),
    ] {
        measure(&mut d, a, b);
        d.app.set_drawing_distance(metres);
        assert_eq!(percent(&d), before, "{a:?} {b:?} {metres}");
    }
    // A measurement of another page is not used here.
    let other = d.app.current_page.unwrap();
    d.app.new_floor_plan_page();
    d.frame();
    let then = drawing_state(d.doc().project().page(other).unwrap());
    let ends = [Point::new(0.0, 0.0), Point::new(10.0, 0.0)];
    d.app.wb.floor_plan_measure = Some((other, ends, then));
    let here = d.app.current_page.unwrap();
    d.app.set_drawing_distance(3.0);
    let changed = &d.doc().project().page(here).unwrap().properties;
    assert!(crate::app::background_panel::Placement::of(changed).percent == 100.0);
}

#[test]
fn a_short_distance_and_a_short_line_still_count() {
    let (_dir, mut d) = example_with_panel();
    let before = percent(&d);
    // 0.5 m over half a millimetre of paper: 0.025 m at 1:50, so twenty times.
    measure(&mut d, (14.0, 14.0), (14.5, 14.0));
    d.app.set_drawing_distance(0.5);
    assert!(
        (percent(&d) - before * 20.0).abs() < 1e-6,
        "{}",
        percent(&d)
    );
}

#[test]
fn the_second_click_of_set_scale_opens_the_panel_again() {
    let (_dir, mut d) = example_with_panel();
    d.app
        .begin_plan_line(novo_editor::tool::LineKind::Calibrate);
    d.app.wb.floor_plan = false;
    d.frame();
    d.click(Point::new(14.0, 14.0));
    d.click(Point::new(134.0, 14.0));
    d.frame();
    assert!(d.app.wb.floor_plan_measure.is_some());
    assert!(d.app.wb.floor_plan);
}

#[test]
fn removing_a_bath_is_offered_only_when_there_is_one() {
    let (_dir, mut d) = example_with_panel();
    assert!(!shows(&mut d, "Remove last bath or shower"));
    assert!(!shows(&mut d, "Zones are judged"));
    // Two clicks on one line are no bath.
    d.app
        .add_tray(&[Point::new(16.0, 100.0), Point::new(50.0, 100.0)]);
    d.frame();
    assert!(!shows(&mut d, "Remove last bath or shower"));
    // The Bathroom heading keeps its distance from what stands above it.
    let all = widgets(&mut d);
    let heading = all
        .iter()
        .find(|w| w.0.eq_ignore_ascii_case("bathroom"))
        .expect("heading")
        .1;
    let above = all
        .iter()
        .filter(|w| w.1.max.y <= heading.min.y && w.1.min.x >= heading.min.x - 4.0)
        .map(|w| w.1.max.y)
        .fold(0.0_f32, f32::max);
    assert!(heading.min.y - above >= 14.0, "{}", heading.min.y - above);
    d.app
        .add_tray(&[Point::new(16.0, 100.0), Point::new(50.0, 120.0)]);
    d.frame();
    d.frame();
    assert!(shows(&mut d, "Remove last bath or shower"));
    assert!(shows(&mut d, "Zones are judged"));
}

#[test]
fn removing_a_switch_letter_waits_for_its_button() {
    let (_dir, mut d) = example_with_panel();
    let page = d.app.current_page.unwrap();
    let letters = |d: &Drive| {
        plan::points(d.doc().project(), Some(page))
            .filter_map(novo_checks::plan::switching::group_of)
            .count()
    };
    let point = |d: &Drive, lettered: bool| {
        plan::points(d.doc().project(), Some(page))
            .find(|s| novo_checks::plan::switching::group_of(s).is_some() == lettered)
            .unwrap()
            .id
    };
    let had = letters(&d);
    let plain = point(&d, false);
    d.select(plain);
    d.frame();
    assert!(!shows(&mut d, "Remove letter"));
    let lettered = point(&d, true);
    d.select(lettered);
    d.frame();
    d.frame();
    assert!(shows(&mut d, "Remove letter"));
    assert_eq!(letters(&d), had);
}

#[test]
fn a_changed_drawing_drops_the_question_for_a_distance() {
    let (_dir, mut d) = example_with_panel();
    // Another page scale: the two clicks no longer mean the same length.
    measure(&mut d, (14.0, 14.0), (134.0, 14.0));
    assert!(shows(&mut d, ASKS));
    d.app.set_floor_plan_scale(100.0);
    d.frame();
    assert!(!shows(&mut d, ASKS));
    let before = percent(&d);
    d.app.set_drawing_distance(6.0);
    assert_eq!(percent(&d), before);
    // Undo after the clicks.
    measure(&mut d, (14.0, 14.0), (134.0, 14.0));
    d.app.undo_redo(false);
    d.frame();
    assert!(!shows(&mut d, ASKS));
    // Another page, and back: still asked, the drawing did not change.
    let page = d.app.current_page;
    measure(&mut d, (14.0, 14.0), (134.0, 14.0));
    d.app.current_page = None;
    d.frame();
    assert!(!shows(&mut d, ASKS));
    d.app.current_page = page;
    d.frame();
    assert!(shows(&mut d, ASKS));
}

#[test]
fn a_page_scale_changed_between_the_two_clicks_starts_the_measuring_again() {
    let (_dir, mut d) = example_with_panel();
    d.app
        .begin_plan_line(novo_editor::tool::LineKind::Calibrate);
    d.frame();
    d.click(Point::new(14.0, 14.0));
    d.app.set_floor_plan_scale(100.0);
    d.frame();
    // This click is a first click again, the next one the second.
    d.click(Point::new(134.0, 14.0));
    d.frame();
    assert!(d.app.wb.floor_plan_measure.is_none());
    d.click(Point::new(14.0, 14.0));
    d.frame();
    assert!(d.app.wb.floor_plan_measure.is_some());
}
