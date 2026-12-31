//! The example project: Open example on the start panel and in the command
//! field (docs/ONBOARDING-DESIGN.md §1).

use novo_core::{DeviceTag, PageKind};

use crate::actions::Action;
use crate::app::example::EXAMPLE_NAME;
use crate::app::gate1_tests::Drive;

fn drive() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let d = Drive::new(&dir.path().join("untitled"));
    (dir, d)
}

/// The starter has the room its door needs; a test about a warning takes some of it away.
fn crowd_the_door(d: &mut Drive) {
    let doc = d.app.backend.document_mut().expect("open");
    doc.transact("Less room in front", |tx| {
        let cab = tx
            .project()
            .structures()
            .find(|s| s.enclosure)
            .expect("a cabinet")
            .id;
        tx.set_property(
            cab,
            novo_layout::model::keys::FRONT_CLEARANCE,
            Some(novo_core::Value::Float(250.0)),
        )
    })
    .expect("set");
}

fn tags(d: &Drive) -> Vec<String> {
    let mut tags: Vec<String> = d
        .doc()
        .project()
        .devices()
        .map(|dev| dev.tag.to_string())
        .collect();
    tags.sort();
    tags
}

#[test]
fn open_example_works_with_no_project_and_shows_the_motor_starter() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    assert!(d.app.document().is_none());
    assert!(d.app.is_enabled(Action::OpenExample));
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();

    let project = d.doc().project();
    assert_eq!(project.info().name, EXAMPLE_NAME);
    for tag in [
        "=A1+CAB-K1",
        "=A1+CAB-F2",
        "=A1+CAB-X1",
        "=A1+FLD-M1",
        "=A1+CAB-S0",
        "=A1+CAB-S1",
    ] {
        let tag = DeviceTag::parse(tag).unwrap();
        assert_eq!(project.devices_by_tag(&tag).len(), 1, "{tag}");
    }
    let drawn = project
        .pages_in_order()
        .into_iter()
        .filter(|p| !matches!(p.kind, PageKind::Generated { .. }))
        .count();
    assert_eq!(drawn, 2, "main and control circuit");
    assert!(
        project.pages().count() > drawn,
        "generated pages come with it"
    );
    assert!(d.app.current_page().is_some());
}

#[test]
fn the_example_has_no_error_level_problem() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    let errors: Vec<_> = novo_checks::check(d.doc().project())
        .into_iter()
        .filter(|p| p.severity == novo_checks::Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn the_example_states_its_supply_so_the_single_line_diagram_has_figures() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    let sl = novo_checks::single_line::single_line(
        d.doc().project(),
        &d.doc().project().netlist(),
        &novo_checks::calc::tables::TableSet::builtin(),
        &Default::default(),
    );
    assert!((sl.supply_ik_ka.value.unwrap() - 6.0).abs() < 1e-9);
    assert!(sl.nodes.iter().skip(1).any(|n| n.ik_ka.value.is_some()));
    // The motor feeder has its overload relay wired in.
    assert!(
        sl.nodes
            .iter()
            .filter_map(|n| n.link.as_ref())
            .any(|l| !l.inline.is_empty())
    );
}

#[test]
fn opening_the_example_twice_gives_the_same_project() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    let first = tags(&d);
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    assert_eq!(tags(&d), first);
}

#[test]
fn closing_the_example_untouched_leaves_nothing_under_unsaved() {
    let (dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    assert!(!d.app.is_dirty(), "marked saved once drawn");
    d.app.run(&ctx, Action::CloseProject);
    d.frame();
    assert!(d.app.backend.unsaved_projects().is_empty());
    let left = std::fs::read_dir(dir.path().join("untitled"))
        .map(|rd| rd.count())
        .unwrap_or(0);
    assert_eq!(left, 0, "the temporary file is gone");
}

#[test]
fn an_edited_example_is_kept_like_any_unsaved_project() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    d.place("mcb3", 120.0, 48.0);
    d.frame();
    assert!(d.app.is_dirty());
    // Closing asks; a project closed without an answer (a shutdown) is kept.
    d.app.run(&ctx, Action::CloseProject);
    assert!(d.app.modal_open());
    d.app.leaving = None;
    d.app.backend.close().unwrap();
    assert_eq!(d.app.backend.unsaved_projects().len(), 1);
}

#[test]
fn the_example_replaces_an_open_project() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    assert_eq!(d.doc().project().info().name, EXAMPLE_NAME);
    assert_eq!(tags(&d).len(), 9, "nine devices, the two strips included");
}

#[test]
fn the_example_cabinet_has_an_assembly_heat_verification_that_names_what_is_open() {
    use crate::app::calculations::assembly_heat::{AssemblyForm, build_input};
    use novo_thermal::assembly::{Source, Verdict, verify};

    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    let project = d.doc().project();
    let input = build_input(project, &AssemblyForm::default()).expect("the example has a cabinet");
    assert!(
        !input.devices.is_empty(),
        "the placed devices are heat sources"
    );
    let r = verify(&input);
    assert!(r.total_w > 0.0 && r.rise_mean_k.is_finite() && r.rise_mean_k > 0.0);
    // Nothing the engineer did not state may count as verified.
    assert_ne!(r.verdict, Verdict::VerifiedByCalculation);
    assert!(r.lines.iter().any(|l| l.source != Source::Missing));
}

#[test]
fn the_example_cabinet_is_complete_and_simulates() {
    use novo_core::{RailKind, Structure};
    use novo_thermal::bridge::{BridgeOptions, scenario_from_project};

    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    let project = d.doc().project();

    let cab: &Structure = project
        .structures()
        .find(|s| s.enclosure)
        .expect("the example has a cabinet");
    assert!(cab.plate.is_some(), "mounting plate");
    let enclosure = novo_layout::model::enclosure_of(project, cab.id)
        .expect("interior width, height and depth are set");
    assert!(enclosure.plate_setback > 0.0, "plate setback");
    assert!(enclosure.door.is_some(), "a door with a hinge side");
    let rails = |kind| {
        project
            .all::<novo_core::Rail>()
            .filter(move |r| r.kind == kind)
    };
    assert!(rails(RailKind::DinRail).count() > 0, "DIN rails");
    assert!(rails(RailKind::Duct).count() > 0, "ducts");

    // Every device of the cabinet is placed (Place all has nothing left).
    let layout = novo_layout::model::load(project, cab.id).unwrap();
    assert_eq!(
        layout.placements.len(),
        novo_layout::model::candidates(project, cab.id).len()
    );
    assert!(layout.placements.iter().all(|p| !p.size.guessed));

    // The heat scenario builds with nothing guessed or missing.
    let bridge = scenario_from_project(project, cab.id, &BridgeOptions::default())
        .expect("no missing-interior or missing-plate error");
    assert!(bridge.report.guessed_size.is_empty(), "{:?}", bridge.report);
    assert!(bridge.report.without_loss.is_empty(), "{:?}", bridge.report);
    assert!(
        bridge.report.without_depth.is_empty(),
        "{:?}",
        bridge.report
    );
    assert!(bridge.report.unplaced.is_empty(), "{:?}", bridge.report);
    assert!(bridge.report.total_loss_w > 10.0, "{:?}", bridge.report);

    // A coarse steady solve gives a believable result: devices run warmer
    // than the surroundings, and the hottest is well below boiling.
    let result = novo_thermal::simulate_steady_with(
        &bridge.scenario,
        novo_thermal::Options {
            bands: false,
            advice: false,
        },
    )
    .expect("the solve runs");
    let hottest = result
        .devices
        .iter()
        .map(|dev| dev.surface_c)
        .fold(f64::MIN, f64::max);
    assert!(
        hottest > result.ambient_c && hottest < 100.0,
        "hottest device {hottest} C, ambient {} C",
        result.ambient_c
    );

    // The catalogue losses are planning estimates, and the heat view says so.
    let items = crate::app::heat::items_of(project, &layout, &|id| id.to_string());
    let with_loss = items.iter().filter(|i| i.loss_known).count();
    assert!(with_loss > 0);
    assert!(
        items
            .iter()
            .filter(|i| i.loss_known)
            .all(|i| i.loss_estimated),
        "every loss of the example is an estimate: {items:?}"
    );
}

#[test]
fn the_example_wires_are_numbered_and_commissioning_names_them_by_number() {
    use novo_commissioning::{Target, targets};
    use novo_reports::{Report, WireList};
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    let project = d.doc().project();
    let unnumbered: Vec<_> = project
        .wires()
        .filter(|w| w.number.as_deref().is_none_or(str::is_empty))
        .map(|w| w.id)
        .collect();
    assert!(unnumbered.is_empty(), "unnumbered wires: {unnumbered:?}");
    let list = WireList.generate(project);
    let section = &list.sections[0];
    let col = section.column("number").expect("wire number column");
    assert!(!section.rows.is_empty());
    for row in &section.rows {
        assert!(
            !row.cells[col].to_string().is_empty(),
            "a wire-list row without a number: {row:?}"
        );
    }
    let wires: Vec<_> = targets(project)
        .into_iter()
        .filter_map(|t| match t.target {
            Target::Wire(id) => Some((id, t.label)),
            _ => None,
        })
        .collect();
    assert!(!wires.is_empty());
    for (id, label) in wires {
        assert_ne!(label, id.to_string(), "commissioning names a wire by id");
    }
}

/// Round trip: the example project written as PXF and read back into an
/// empty project keeps its devices, terminals, cables and pages, and says
/// what it did not keep. Passing proves the file agrees with this reader,
/// not that EPLAN accepts it.
#[test]
fn the_example_survives_a_pxf_round_trip() {
    use novo_core::Document;
    use novo_interop::eplan::pxf::{
        PxfOptions, PxfWriteOptions, plan_pxf, read_pxf_str, write_pxf,
    };

    let mut doc = Document::default();
    crate::app::example::build_example(&mut doc).unwrap();
    let before = doc.project();
    let out = write_pxf(before, &PxfWriteOptions::default());
    let file = read_pxf_str(&out.text).unwrap();
    let mut again = Document::default();
    let plan = plan_pxf(again.project(), &file, &PxfOptions::default());
    plan.apply(&mut again).unwrap();
    let after = again.project();

    let tags = |p: &novo_core::Project| {
        let mut v: Vec<String> = p.devices().map(|d| d.tag.to_string()).collect();
        v.sort();
        v
    };
    let drawn_devices = |p: &novo_core::Project| {
        p.devices()
            .filter(|d| {
                p.symbols().any(|s| {
                    matches!(&s.role, novo_core::SymbolRole::Device { device, .. } if *device == d.id)
                })
            })
            .count()
    };
    // Devices that carry a symbol come back; the rest are only in the report.
    let missing: Vec<String> = tags(before)
        .into_iter()
        .filter(|t| !tags(after).contains(t))
        .collect();
    assert!(missing.is_empty(), "devices not back: {missing:?}");
    assert_eq!(before.cables().count(), after.cables().count());
    assert_eq!(
        before.pages().count(),
        after.pages().count(),
        "{}",
        out.report.text()
    );
    // No EPLAN symbol table was given, so the symbols are written without a
    // reference and nothing is drawn on the way back: the report says so.
    assert!(drawn_devices(before) > 0);
    assert_eq!(drawn_devices(after), 0);
    let text = out.report.text();
    assert!(text.contains("without a symbol reference"), "{text}");
    assert!(
        before.wires().count() == 0 || text.contains("wires"),
        "{text}"
    );
    let cores = |p: &novo_core::Project| p.cables().map(|c| c.cores.len()).sum::<usize>();
    assert_eq!(cores(before), cores(after));
    assert_eq!(before.terminals().count(), after.terminals().count());
}

#[test]
fn the_example_cabinet_door_room_problem_is_a_flag_on_the_plate() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    crowd_the_door(&mut d);
    d.frame();
    let _ = d.app.shown_problems();
    d.app.sync_flags();
    let p = d.doc().project();
    let cab = p
        .structures()
        .find(|s| s.tag.to_string() == "+CAB")
        .unwrap();
    let l = novo_layout::model::load(p, cab.id).unwrap();
    let flags = crate::app::cabinet::flags::plate_flags(&d.app.wb.flags.store, &l, cab.id);
    assert!(
        flags
            .iter()
            .any(|f| f.detail.0.iter().any(|t| t.contains("more room in front"))),
        "{flags:?}"
    );
}

#[test]
fn the_starter_example_opens_without_an_error_or_a_warning() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    for _ in 0..200 {
        d.frame();
        if !d.app.checks_pending() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let summary = novo_checks::Summary::of(d.app.shown_problems());
    assert_eq!((summary.errors, summary.warnings), (0, 0));
}

#[test]
fn open_example_starts_with_an_empty_undo_history() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    assert!(!d.app.is_enabled(Action::Undo), "nothing to undo yet");
    assert!(!d.app.is_enabled(Action::Redo));
    assert!(!d.doc().is_dirty());
    let before = tags(&d);
    d.app.run(&ctx, Action::Undo);
    d.frame();
    assert_eq!(tags(&d), before);
    assert!(!d.doc().is_dirty(), "Ctrl+Z must not dirty a fresh example");
}

/// The part text says "AC-3 9 A": the Inspector's AC-3 current input must
/// say the same, from the same source (audit C-49).
#[test]
fn the_example_parts_state_the_same_ac3_current_in_text_and_input() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    let project = d.doc().project();
    let mut checked = 0;
    for device in project.devices() {
        let Some(part) = device.parts.first().and_then(|&p| project.part(p)) else {
            continue;
        };
        let Some(stated) = ac3_in_text(&part.description) else {
            continue;
        };
        let info = crate::app::inspector::device_info(project, None, None, device.id).unwrap();
        let at = crate::app::inspector::DEVICE_INPUTS
            .iter()
            .position(|(key, ..)| *key == "ac3_current_a")
            .unwrap();
        let (shown, _) = &info.calc_inputs[at];
        assert_eq!(
            shown.parse::<f64>().ok(),
            Some(stated),
            "{}: the text says AC-3 {stated} A",
            device.tag
        );
        checked += 1;
    }
    assert!(
        checked > 0,
        "the example has a contactor with an AC-3 rating"
    );
}

/// The number in "AC-3 9 A" of a part description.
fn ac3_in_text(description: &str) -> Option<f64> {
    let rest = description.split("AC-3 ").nth(1)?;
    rest.split_whitespace().next()?.parse().ok()
}

#[test]
fn reopening_a_saved_project_adds_no_pages_and_is_clean() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    crate::app::route_all_tests::wired_cabinet(&mut d);
    let saved_pages = d.doc().project().pages().count();
    let file = dir.path().join("Reopen.novo");
    assert!(d.app.save_to(&file));
    d.app.run(&ctx, Action::CloseProject);
    d.frame();
    // A fresh window, as after restarting the program.
    let mut e = Drive::new(&dir.path().join("untitled2"));
    e.app.open_path(&file);
    e.frame();
    let pages = e.doc().project().pages().count();
    assert_eq!(
        pages, saved_pages,
        "opening shows the file as it was saved: {saved_pages} -> {pages}"
    );
    assert_eq!(e.app.saved_state(), "Saved");
    assert!(
        !e.app.is_enabled(Action::Undo),
        "nothing to undo after opening, but: {:?}",
        e.doc().undo_label()
    );
    let ctx = e.ctx.clone();
    e.app.run(&ctx, Action::Undo);
    e.frame();
    assert_eq!(
        e.doc().project().pages().count(),
        pages,
        "undo changes nothing: opening added nothing"
    );
}

#[test]
fn an_io_list_imported_next_to_the_report_pages_gets_the_next_free_page_numbers() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::actions::Action::OpenStarterExample);
    d.frame();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../novo-plc/tests/fixtures/io-list-demo.csv");
    assert!(d.app.plc_import_list_from(&fixture));
    let review = d.app.wb.plc.list.take().expect("the review is open");
    d.app.apply_plc_list(&review);
    d.frame();
    let names: Vec<String> = d
        .doc()
        .project()
        .pages_in_order()
        .iter()
        .map(|p| p.name.clone())
        .collect();
    assert!(
        names.iter().all(|n| !n.contains("new")),
        "page names after the import: {names:?}"
    );
    let mut sorted = names.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), names.len(), "{names:?}");
    // The example's drawn pages are 1 and 2: the three cards follow as 3, 4, 5.
    for n in ["3", "4", "5"] {
        assert!(names.iter().any(|p| p == n), "{n} in {names:?}");
    }
}

#[test]
fn clearing_the_last_warning_says_so_once_and_opening_a_project_does_not() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    crowd_the_door(&mut d);
    for _ in 0..200 {
        d.frame();
        if !d.app.checks_pending() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    d.frame();
    let said = |d: &Drive| {
        d.app
            .messages()
            .iter()
            .filter(|m| m.text == "No errors or warnings left")
            .count()
    };
    let before = d.app.wb.issue_ui.last_total;
    assert!(
        before.is_some_and(|n| n > 0),
        "the crowded door is a warning"
    );
    assert_eq!(said(&d), 0);
    // The warning is fixed: the next finished check is clean.
    let revision = d.doc().project().revision();
    d.app.wb.issue_ui.problems = Some((revision, Vec::new()));
    d.frame();
    assert_eq!(said(&d), 1);
    d.frame();
    assert_eq!(said(&d), 1, "once, not every frame");
}

#[test]
fn a_new_project_after_one_with_warnings_does_not_say_the_issues_were_cleared() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    crowd_the_door(&mut d);
    for _ in 0..200 {
        d.frame();
        if !d.app.checks_pending() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    d.frame();
    assert!(d.app.wb.issue_ui.last_total.is_some_and(|n| n > 0));
    d.app.run(&ctx, Action::NewProject);
    for _ in 0..200 {
        d.frame();
        if !d.app.checks_pending() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    d.frame();
    d.frame();
    let said = d
        .app
        .messages()
        .iter()
        .filter(|m| m.text == "No errors or warnings left")
        .count();
    assert_eq!(said, 0, "nothing was fixed, the project is new");
}

#[test]
fn what_a_list_row_rests_on_is_lit_on_the_drawing_for_one_frame_only() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    let wire = d.doc().project().wires().next().unwrap().id;
    let lit = novo_canvas::model::item_id(novo_core::AnyId::Wire(wire));
    d.app.wb.pointer.hover_preview = vec![novo_core::AnyId::Wire(wire)];
    d.app.highlight_related();
    assert!(
        d.app
            .canvas
            .schematic()
            .unwrap()
            .canvas
            .related()
            .contains(&lit)
    );
    // Nothing sets it again: the next frame puts the light out.
    d.app.highlight_related();
    assert!(
        !d.app
            .canvas
            .schematic()
            .unwrap()
            .canvas
            .related()
            .contains(&lit)
    );
}

/// Kit generators and add-on examples open through `open_built`: what they leave open gets an
/// estimated planning value, and a value the kit set is kept (AC-12).
#[test]
fn a_built_kit_project_opens_with_marked_planning_values_and_keeps_its_own() {
    let (_dir, mut d) = drive();
    let kit = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/crane-kit/pack/data/examples/default-crane");
    let read = |_: &str, path: &str| {
        std::fs::read_to_string(kit.join(path.trim_start_matches("default-crane/")))
            .map_err(|e| e.to_string())
    };
    let example =
        novo_examples::external::load_one("crane-kit", "default-crane/example.toml", &read)
            .unwrap();
    d.app.open_built(
        "Crane",
        |doc| {
            let changes = novo_examples::build::build_spec(doc, &example.spec)
                .unwrap()
                .changes;
            doc.transact("kit value", |tx| {
                tx.set_info(|info| {
                    info.properties
                        .insert("supply.short_circuit_ka".into(), 3.0.into());
                })
            })?;
            Ok(changes)
        },
        "welcome",
        false,
    );
    d.frame();
    let project = d.doc().project();
    let props = &project.info().properties;
    assert_eq!(props.get("supply.short_circuit_ka"), Some(&3.0.into()));
    assert!(!props.contains_key("supply.short_circuit_ka_basis"));
    let left = novo_checks::calc_plan::plan_inputs(project, &project.netlist(), true);
    assert!(left.is_empty(), "{} inputs still open", left.len());
    assert!(project.devices().any(|dev| {
        dev.properties
            .keys()
            .any(|k| k.ends_with(novo_checks::calc_plan::BASIS_SUFFIX))
    }));
}
