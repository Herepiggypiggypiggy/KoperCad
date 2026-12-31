//! The electrical inputs, the per-wire and per-device calculation inputs
//! and the Calculations view: entered in the UI, read by the checks, one
//! undo step each, and reachable from the Check menu and the palette.

use novo_checks::calc::tables::TableSet;
use novo_checks::calc_view::{StarterChoice, calc_sheet};
use novo_checks::{ProblemKind, check};
use novo_tests::{MotorStarter, motor_starter};

use crate::actions::Action;
use crate::app::electrical::{LIMITS, MACHINE, SUPPLY, parse_input};
use crate::app::gate1_tests::Drive;
use crate::app::inspector::parse_device_input;
use crate::app::wire::panel::{WireEdit, apply, facts};

fn open() -> (tempfile::TempDir, Drive, MotorStarter) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let ms = motor_starter(d.app.backend.document_mut().unwrap()).unwrap();
    d.frame();
    (dir, d, ms)
}

fn count(d: &Drive, kind: ProblemKind) -> usize {
    check(d.app.backend.document().unwrap().project())
        .into_iter()
        .filter(|p| p.kind == kind)
        .count()
}

#[test]
fn the_three_commands_exist_sit_in_the_check_menu_and_open_their_windows() {
    for id in [
        "check.calculations",
        "check.electrical_inputs",
        "check.safety",
    ] {
        assert!(novo_workflow::commands::is_known(id), "{id}");
        assert!(crate::app::workbench::app_runs(id), "{id} is greyed");
        assert!(
            novo_workflow::menus::entries("Check")
                .iter()
                .any(|(info, _)| info.id == id),
            "{id} is not in the Check menu"
        );
    }
    let (_dir, mut d, _) = open();
    d.app.wb.queued.push("check.calculations");
    d.frame();
    assert!(d.app.wb.engineering.calculations.is_some());
    d.app.wb.queued.push("check.electrical_inputs");
    d.frame();
    assert!(d.app.wb.engineering.electrical.is_some());
    d.app.wb.queued.push("check.safety");
    d.frame();
    assert!(d.app.wb.engineering.safety.is_some());
    // The same command again closes it.
    d.app.wb.queued.push("check.calculations");
    d.frame();
    assert!(d.app.wb.engineering.calculations.is_none());
}

#[test]
fn project_inputs_are_parsed_and_refused_with_a_reason() {
    use novo_core::Value;
    let ik = &SUPPLY[1];
    assert_eq!(parse_input(ik, " 10,5 ").unwrap(), Some(Value::Float(10.5)));
    assert_eq!(parse_input(ik, "").unwrap(), None);
    assert!(
        parse_input(ik, "lots")
            .unwrap_err()
            .contains("positive number")
    );
    assert!(parse_input(ik, "-3").is_err());
    let phases = MACHINE.iter().find(|f| f.integer).unwrap();
    assert_eq!(parse_input(phases, "3").unwrap(), Some(Value::Int(3)));
    assert!(parse_input(phases, "2.5").is_err());
    assert!(LIMITS.iter().any(|f| f.key == "panel.sccr_ka"));
    assert!(LIMITS.iter().any(|f| f.key == "check.voltage_drop_pct"));
}

#[test]
fn a_supply_and_a_breaking_capacity_entered_in_the_ui_make_the_check_speak_and_undo_silences_it() {
    let (_dir, mut d, ms) = open();
    let ctx = d.ctx.clone();
    assert_eq!(
        count(&d, ProblemKind::ShortCircuit),
        0,
        "silent without inputs"
    );

    assert!(d.app.apply_electrical_input(&SUPPLY[1], "10"));
    d.app.set_device_input(ms.f1, "breaking_capacity_ka", "6");
    d.frame();
    assert_eq!(count(&d, ProblemKind::ShortCircuit), 1);

    // Each entry is one undo step.
    d.app.run(&ctx, Action::Undo);
    assert_eq!(count(&d, ProblemKind::ShortCircuit), 0);
    d.app.run(&ctx, Action::Undo);
    assert!(
        !d.app
            .backend
            .document()
            .unwrap()
            .project()
            .info()
            .properties
            .contains_key("supply.short_circuit_ka")
    );
}

#[test]
fn a_bad_entry_changes_nothing_and_tells_the_user() {
    let (_dir, mut d, ms) = open();
    assert!(!d.app.apply_electrical_input(&SUPPLY[1], "lots"));
    d.app.set_device_input(ms.f1, "trip_curve", "Z");
    d.app.set_device_input(ms.f1, "rated_current_a", "-1");
    let project = d.app.backend.document().unwrap().project();
    assert!(
        !project
            .info()
            .properties
            .contains_key("supply.short_circuit_ka")
    );
    assert!(
        !project
            .device(ms.f1)
            .unwrap()
            .properties
            .contains_key("trip_curve")
    );
    assert!(parse_device_input("trip_curve", "c").unwrap().is_some());
    assert!(parse_device_input("rated_current_a", "").unwrap().is_none());
}

#[test]
fn wire_length_and_load_are_edited_on_the_wire_and_feed_the_calculation_sheet() {
    let (_dir, mut d, ms) = open();
    let wire = ms.motor_wires[0];
    d.app.apply_electrical_input(&SUPPLY[1], "10");
    {
        let doc = d.app.backend.document_mut().unwrap();
        doc.transact("inputs", |tx| {
            apply(tx, &[wire], &WireEdit::Length("100".into()))
                .map_err(novo_core::ModelError::Format)?;
            apply(tx, &[wire], &WireEdit::Load("16".into())).map_err(novo_core::ModelError::Format)
        })
        .unwrap();
        let f = facts(doc.project(), wire).unwrap();
        assert_eq!((f.length.as_str(), f.load.as_str()), ("100", "16"));
        let bad = doc.transact("bad", |tx| {
            apply(tx, &[wire], &WireEdit::Length("far".into()))
                .map_err(novo_core::ModelError::Format)
        });
        assert!(bad.is_err());
    }
    d.app.set_device_input(ms.f1, "rated_current_a", "16");
    d.app.set_device_input(ms.f1, "trip_curve", "c");
    let project = d.app.backend.document().unwrap().project();
    let sheet = calc_sheet(
        project,
        &project.netlist(),
        StarterChoice::default(),
        &TableSet::builtin(),
    );
    assert!(sheet.supply.is_some());
    assert!(sheet.planning_values, "the planning-value warning applies");
    assert!(sheet.circuits.iter().any(|c| c.device == ms.f1));
}

#[test]
fn the_calculations_window_draws_with_and_without_inputs() {
    let (_dir, mut d, ms) = open();
    d.app.wb.queued.push("check.calculations");
    d.frame();
    d.frame();
    d.app.apply_electrical_input(&SUPPLY[1], "10");
    d.app.set_device_input(ms.f1, "rated_current_a", "16");
    d.frame();
    d.frame();
    let win = d
        .app
        .wb
        .engineering
        .calculations
        .as_ref()
        .expect("window stays open");
    let sheet = win.sheet().expect("sheet is built");
    let text = crate::app::calculations::sheet_text(sheet);
    assert!(text.contains("planning values"), "{text}");
    assert!(text.contains("Supply:"), "{text}");
}

#[test]
fn rows_that_read_the_ampacity_tables_say_planning_value_in_the_copy_text() {
    let (_dir, mut d, ms) = open();
    d.app.apply_electrical_input(&SUPPLY[1], "10");
    d.app.set_device_input(ms.f1, "rated_current_a", "16");
    d.app.set_device_input(ms.f1, "trip_curve", "c");
    d.app.set_device_input(ms.f1, "breaking_capacity_ka", "10");
    {
        let doc = d.app.backend.document_mut().unwrap();
        let wires: Vec<_> = doc
            .project()
            .all::<novo_core::Wire>()
            .map(|w| w.id)
            .collect();
        doc.transact("inputs", |tx| {
            for wire in &wires {
                for edit in [
                    WireEdit::Section("1.5".into()),
                    WireEdit::Length("100".into()),
                    WireEdit::Load("16".into()),
                ] {
                    apply(tx, &[*wire], &edit).map_err(novo_core::ModelError::Format)?;
                }
            }
            Ok(())
        })
        .unwrap();
    }
    let project = d.app.backend.document().unwrap().project();
    let sheet = calc_sheet(
        project,
        &project.netlist(),
        StarterChoice::default(),
        &TableSet::builtin(),
    );
    let rows: Vec<_> = sheet
        .circuits
        .iter()
        .filter_map(|c| c.report.as_ref())
        .flat_map(|r| r.rows.iter())
        .collect();
    assert!(
        rows.iter().any(|r| r.title == "Overload"),
        "the motor starter has a judged circuit: {:?} {:?}",
        sheet.missing,
        sheet
            .circuits
            .iter()
            .map(|c| &c.missing)
            .collect::<Vec<_>>()
    );
    let text = crate::app::calculations::sheet_text(&sheet);
    assert!(
        text.contains("Overload: IEC 60364-4-43 §433.1 (planning value)"),
        "{text}"
    );
    assert!(
        text.contains("Voltage drop: IEC 60364-5-52 Annex G (planning value)"),
        "{text}"
    );
    assert!(
        !text.contains("Breaking capacity: IEC 60364-4-43 §434.5.1 (planning"),
        "only the table-based rows carry the label: {text}"
    );
}

#[test]
fn safety_functions_edited_in_the_window_are_stored_and_raise_problems() {
    use novo_checks::safety::{FUNCTIONS_KEY, SafetyFunction};
    let (_dir, mut d, _) = open();
    d.app.wb.queued.push("check.safety");
    d.frame();
    let mut f = SafetyFunction::new("Guard");
    f.severity = "S2".into();
    f.frequency = "F2".into();
    f.avoidance = "P2".into();
    for b in &mut f.blocks {
        b.category = "B".into();
        b.dc_percent = 0.0;
        b.ccf = 0;
        b.channel1[0].value = Some(5.0);
        b.channel1[0].basis = novo_checks::safety::Basis::Mttfd;
    }
    {
        let win = d.app.wb.engineering.safety.as_mut().unwrap();
        win.bound.list = vec![f];
        win.bound.dirty = true;
    }
    d.frame();
    d.frame();
    let project = d.app.backend.document().unwrap().project();
    assert!(project.info().properties.contains_key(FUNCTIONS_KEY));
    assert_eq!(novo_checks::safety::functions(project).len(), 1);
    assert_eq!(count(&d, ProblemKind::SafetyLevelNotMet), 1);
}

/// The lessons point at the Safety functions window and tick on what it stores: the controls
/// register their anchors, and a real click on one changes the stored function.
#[test]
fn the_safety_window_registers_its_controls_and_a_click_changes_the_stored_function() {
    use novo_checks::safety::functions;
    let (_dir, mut d, _) = open();
    d.app.wb.queued.push("check.safety");
    d.frame();
    d.frame();
    let before = functions(d.app.backend.document().unwrap().project()).len();
    let rect = d
        .app
        .learn_drawn("safety.new_function")
        .expect("the New safety function button is anchored");
    d.pointer_click(rect.center(), false);
    d.frame();
    d.frame();
    d.frame();
    let stored = functions(d.app.backend.document().unwrap().project());
    assert_eq!(stored.len(), before + 1);
    assert_eq!(
        stored.last().unwrap().severity,
        "S2",
        "a new function starts at S2"
    );
    for id in [
        "safety.severity.s1",
        "safety.exposure.f2",
        "safety.avoidance.p2",
        "safety.stop.estop",
        "safety.stop.category",
        "safety.reset.auto",
        "safety.latching",
        "safety.restart_on_reset",
        "safety.tab.distance",
    ] {
        assert!(d.app.learn_drawn(id).is_some(), "{id} is anchored");
    }
    let rect = d.app.learn_drawn("safety.severity.s1").unwrap();
    d.pointer_click(rect.center(), false);
    d.frame();
    d.frame();
    d.frame();
    let stored = functions(d.app.backend.document().unwrap().project());
    assert_eq!(stored.last().unwrap().severity, "S1");
    let rect = d.app.learn_drawn("safety.restart_on_reset").unwrap();
    d.pointer_click(rect.center(), false);
    d.frame();
    d.frame();
    d.frame();
    let stored = functions(d.app.backend.document().unwrap().project());
    assert!(stored.last().unwrap().restart_on_reset);
    // The stop category list opens on a click and its entries are anchored while it is open.
    assert!(d.app.learn_drawn("safety.stop.category.c2").is_none());
    let rect = d.app.learn_drawn("safety.stop.category").unwrap();
    d.pointer_click(rect.center(), false);
    d.frame();
    d.frame();
    let rect = d
        .app
        .learn_drawn("safety.stop.category.c2")
        .expect("the entries of the open list are anchored");
    d.pointer_click(rect.center(), false);
    d.frame();
    d.frame();
    d.frame();
    let stored = functions(d.app.backend.document().unwrap().project());
    assert_eq!(stored.last().unwrap().stop_category, Some(2));
}

/// The block, duty and result controls are anchors, a click on a category segment changes the
/// stored block, and the `set_safety` solve op changes the stored function the same way.
#[test]
fn the_safety_blocks_are_anchored_and_set_safety_changes_the_stored_function() {
    use novo_checks::safety::functions;
    let (_dir, mut d, _) = open();
    d.app.wb.queued.push("check.safety");
    d.frame();
    d.frame();
    let rect = d.app.learn_drawn("safety.new_function").unwrap();
    d.pointer_click(rect.center(), false);
    for _ in 0..3 {
        d.frame();
    }
    for id in [
        "safety.sensor.category.1",
        "safety.sensor.dc",
        "safety.sensor.ccf",
        "safety.logic.category.3",
        "safety.actuator.category.2",
        "safety.duty.cycle",
        "safety.copy",
    ] {
        assert!(d.app.learn_drawn(id).is_some(), "{id} is anchored");
    }
    let rect = d.app.learn_drawn("safety.sensor.category.1").unwrap();
    d.pointer_click(rect.center(), false);
    for _ in 0..3 {
        d.frame();
    }
    let stored = functions(d.app.backend.document().unwrap().project());
    assert_eq!(stored.last().unwrap().blocks[0].category, "1");
    let args = |block: Option<&str>, field: &str, value: serde_json::Value| {
        novo_learn::lesson::SetSafetyArgs {
            function: String::new(),
            block: block.map(str::to_owned),
            field: field.to_owned(),
            value,
        }
    };
    d.app
        .solve_set_safety(&args(Some("sensor"), "dc_percent", 60.0.into()))
        .unwrap();
    d.app
        .solve_set_safety(&args(None, "severity", "S1".into()))
        .unwrap();
    assert!(
        d.app
            .solve_set_safety(&args(None, "severity", 7.into()))
            .is_err(),
        "a value of the wrong type is refused"
    );
    for _ in 0..2 {
        d.frame();
    }
    let stored = functions(d.app.backend.document().unwrap().project());
    let f = stored.last().unwrap();
    assert_eq!(f.blocks[0].dc_percent, 60.0);
    assert_eq!(f.severity, "S1");
}

#[test]
fn closing_the_safety_window_with_an_unwritten_edit_stores_it() {
    use novo_checks::safety::{SafetyFunction, functions};
    let (_dir, mut d, _) = open();
    d.app.wb.queued.push("check.safety");
    d.frame();
    {
        let win = d.app.wb.engineering.safety.as_mut().unwrap();
        win.bound.list = vec![SafetyFunction::new("Typed just before closing")];
        win.bound.dirty = true;
    }
    // Close before any frame had the chance to write it.
    d.app.wb.queued.push("check.safety");
    d.frame();
    assert!(d.app.wb.engineering.safety.is_none());
    let stored = functions(d.app.backend.document().unwrap().project());
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].name, "Typed just before closing");
}

#[test]
fn the_safety_report_is_written_and_says_not_met() {
    use novo_checks::safety::{Basis, SafetyFunction};
    let (dir, mut d, _) = open();
    let mut f = SafetyFunction::new("Guard");
    f.severity = "S2".into();
    f.frequency = "F2".into();
    f.avoidance = "P2".into();
    for b in &mut f.blocks {
        b.category = "B".into();
        b.dc_percent = 0.0;
        b.ccf = 0;
        b.channel1[0].value = Some(5.0);
        b.channel1[0].basis = Basis::Mttfd;
    }
    assert!(d.app.store_safety_functions(&[f]));
    let report =
        crate::app::safety::report::report_input(d.app.backend.document().unwrap().project(), "T");
    let r = novo_reports::safety::safety_report(&report);
    assert_eq!(r.section("summary").unwrap().text_rows()[0][4], "NOT met");
    let path = dir.path().join("guard safety.pdf");
    assert_eq!(
        d.app.write_safety_report(&path).as_deref(),
        Some(path.as_path())
    );
    assert!(std::fs::metadata(&path).unwrap().len() > 500);
    // The success toast says where the file went and offers the folder.
    let toast = d.app.messages().last().unwrap();
    assert_eq!(toast.file.as_deref(), Some(path.as_path()), "{toast:?}");
}

#[test]
fn the_safety_sheets_are_one_page_per_function_with_drawing_locations() {
    use novo_checks::safety::SafetyFunction;
    let (dir, mut d, _) = open();
    assert!(
        d.app
            .store_safety_functions(&[SafetyFunction::new("Guard"), SafetyFunction::new("E-stop")])
    );
    let input =
        crate::app::safety::report::report_input(d.app.backend.document().unwrap().project(), "T");
    let sheets = novo_reports::safety::safety_sheets(&input);
    assert_eq!(sheets.sections.len(), 2);
    assert_eq!(sheets.sections[1].title, "Safety function 2: E-stop");
    let rows = sheets.sections[0].text_rows();
    assert!(
        rows.iter()
            .any(|r| r[0] == "Required" && r[3] == "S2 F1 P1")
    );
    let path = dir.path().join("sheets.pdf");
    assert_eq!(
        d.app.write_safety_pdf(&path, true).as_deref(),
        Some(path.as_path())
    );
    assert!(std::fs::metadata(&path).unwrap().len() > 500);
}

#[test]
fn the_example_has_a_rated_safety_function_and_the_command_exports_its_sheet() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    let project = d.app.backend.document().unwrap().project();
    let list = novo_checks::safety::functions(project);
    assert_eq!(list.len(), 1);
    let rating = novo_checks::safety::rate(project, &list[0]);
    assert_eq!(rating.met(), Some(true), "{rating:?}");
    assert!(novo_workflow::commands::get("export.safety_sheets").is_some());
    d.app.run_command(&ctx, "export.safety_sheets", None);
    d.frame();
    let out = d.app.wb.exports.last.clone().expect("exported");
    assert!(out.to_string_lossy().contains("safety sheets"));
    assert!(std::fs::metadata(out).unwrap().len() > 500);
}

#[test]
fn the_safety_calculator_survives_save_close_and_reopen() {
    use novo_safety::{Category, Severity};
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d.app.wb.queued.push("check.safety");
    d.frame();
    {
        let win = d.app.wb.engineering.safety.as_mut().unwrap();
        win.severity = Severity::S1;
        win.days = 120.0;
        win.subsystems[0].name = "Door switch".into();
        win.subsystems[0].category = Category::C4;
        win.subsystems[0].channel1[0].basis = crate::app::safety::PartBasis::B10d;
        win.subsystems[0].channel1[0].value = 1_000_000.0;
    }
    d.frame();
    d.frame();
    assert!(
        d.app
            .backend
            .document()
            .unwrap()
            .project()
            .info()
            .properties
            .contains_key(crate::app::safety::calc::CALCULATOR_KEY)
    );
    let path = dir.path().join("plant.novo");
    assert!(d.app.save_to(&path));
    d.app.run(&ctx, Action::CloseProject);
    d.frame();
    d.app.open_path_as(&path, false);
    d.frame();
    d.app.wb.queued.push("check.safety");
    d.frame();
    let win = d.app.wb.engineering.safety.as_ref().unwrap();
    assert_eq!(win.severity, Severity::S1);
    assert_eq!(win.days, 120.0);
    assert_eq!(win.subsystems[0].name, "Door switch");
    assert_eq!(win.subsystems[0].category, Category::C4);
    assert_eq!(win.subsystems[0].channel1[0].value, 1_000_000.0);
}

#[test]
fn the_safe_stop_inputs_survive_save_close_and_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d.app.wb.queued.push("check.safety");
    d.frame();
    {
        let win = d.app.wb.engineering.safety.as_mut().unwrap();
        win.stopping.installed_mm = 2345.0;
        win.stopping.series = 4;
    }
    d.frame();
    d.frame();
    assert!(
        d.app
            .backend
            .document()
            .unwrap()
            .project()
            .info()
            .properties
            .contains_key(crate::app::safety::STOPPING_KEY)
    );
    let path = dir.path().join("plant.novo");
    assert!(d.app.save_to(&path));
    d.app.run(&ctx, Action::CloseProject);
    d.frame();
    d.app.open_path_as(&path, false);
    d.frame();
    d.app.wb.queued.push("check.safety");
    d.frame();
    let win = d.app.wb.engineering.safety.as_ref().unwrap();
    assert_eq!(win.stopping.installed_mm, 2345.0);
    assert_eq!(win.stopping.series, 4);
}

#[test]
fn an_untouched_safety_calculator_leaves_no_trace_in_the_project() {
    let (_dir, mut d, _) = open();
    d.app.wb.queued.push("check.safety");
    d.frame();
    d.frame();
    d.app.wb.queued.push("check.safety");
    d.frame();
    assert!(
        !d.app
            .backend
            .document()
            .unwrap()
            .project()
            .info()
            .properties
            .contains_key(crate::app::safety::calc::CALCULATOR_KEY)
    );
    assert!(
        !d.app
            .backend
            .document()
            .unwrap()
            .project()
            .info()
            .properties
            .contains_key(crate::app::safety::STOPPING_KEY)
    );
}

#[test]
fn the_diversity_factor_is_entered_in_the_electrical_inputs_and_refused_above_one() {
    use crate::app::electrical::DISTRIBUTION;
    use novo_core::Value;
    let field = &DISTRIBUTION[0];
    assert_eq!(parse_input(field, "0,8").unwrap(), Some(Value::Float(0.8)));
    assert_eq!(parse_input(field, "1").unwrap(), Some(Value::Float(1.0)));
    assert!(parse_input(field, "1.5").unwrap_err().contains("to 1"));
    assert!(parse_input(field, "0").is_err());
    // The hint says 0.1 to 1: a factor near zero is a typing slip.
    assert!(
        parse_input(field, "0.05")
            .unwrap_err()
            .contains("from 0.1 to 1")
    );
    assert_eq!(parse_input(field, "0.1").unwrap(), Some(Value::Float(0.1)));
    let (_dir, mut d, _ms) = open();
    assert!(!d.app.apply_electrical_input(field, "0.05"));
    assert!(d.app.apply_electrical_input(field, "0.8"));
    // The refusal of the earlier entry is off the screen once a valid one is in.
    assert!(d.app.messages().iter().all(|m| m.dismissed));
    let project = d.app.backend.document().unwrap().project().clone();
    assert_eq!(
        project.info().properties.get(field.key),
        Some(&Value::Float(0.8))
    );
    // A refused entry changes nothing.
    assert!(!d.app.apply_electrical_input(field, "3"));
    let project = d.app.backend.document().unwrap().project().clone();
    assert_eq!(
        project.info().properties.get(field.key),
        Some(&Value::Float(0.8))
    );
    // One undo step.
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::Undo);
    assert!(
        !d.app
            .backend
            .document()
            .unwrap()
            .project()
            .info()
            .properties
            .contains_key(field.key)
    );
}

#[test]
fn a_device_states_its_distance_and_network_in_the_calculation_inputs() {
    use novo_core::Value;
    assert_eq!(
        parse_device_input("distance_m", "400").unwrap(),
        Some(Value::Float(400.0))
    );
    assert!(parse_device_input("distance_m", "-5").is_err());
    assert_eq!(
        parse_device_input("network", " Drive 1 kV ").unwrap(),
        Some(Value::Text("Drive 1 kV".into()))
    );
    assert!(parse_device_input("network", "").unwrap().is_none());
    let keys: Vec<&str> = crate::app::inspector::DEVICE_INPUTS
        .iter()
        .map(|i| i.0)
        .collect();
    for key in ["flc_a", "power_kw", "distance_m", "network"] {
        assert!(keys.contains(&key), "{key}");
    }
}

#[test]
fn licensed_tables_load_from_a_file_and_a_refusal_names_the_line() {
    use crate::app::calculations::read_tables;
    let dir = std::env::temp_dir().join(format!("kopercad-tables-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let good = dir.join("good.csv");
    std::fs::write(
        &good,
        "# edition: test 2009\nampacity,PVC,C,3,1.5,18\nampacity,PVC,C,3,2.5,25\n",
    )
    .unwrap();
    let set = read_tables(&good).unwrap();
    assert!(set.name.contains("licensed copy good.csv"), "{}", set.name);
    let bad = dir.join("bad.csv");
    std::fs::write(&bad, "ampacity,PVC,C,3,1.5,30\nampacity,PVC,C,3,2.5,25\n").unwrap();
    let e = read_tables(&bad).unwrap_err();
    assert!(e.contains("bad.csv") && e.contains("line 2:"), "{e}");
    assert!(
        read_tables(&dir.join("missing.csv"))
            .unwrap_err()
            .contains("cannot read")
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn safety_validation_records_edited_in_the_window_are_stored_and_survive_closing() {
    use novo_checks::safety::SafetyFunction;
    use novo_checks::validation::{Outcome, Record, Validation, validation_of};
    let (_dir, mut d, _) = open();
    d.app.wb.queued.push("check.safety");
    d.frame();
    {
        let win = d.app.wb.engineering.safety.as_mut().unwrap();
        win.bound.list = vec![SafetyFunction::new("Guard")];
        win.bound.dirty = true;
        win.bound.validation.list = vec![Validation {
            function: "Guard".into(),
            start: None,
            records: vec![Record {
                id: "trigger".into(),
                outcome: Outcome::Pass,
                by: "AB".into(),
                ..Record::default()
            }],
        }];
        win.bound.validation.dirty = true;
    }
    d.frame();
    d.frame();
    let stored = validation_of(d.app.backend.document().unwrap().project(), "Guard");
    assert_eq!(stored.records.len(), 1);
    // An edit not yet written when the window closes is kept.
    {
        let win = d.app.wb.engineering.safety.as_mut().unwrap();
        win.bound.validation.list[0].records[0].note = "just before closing".into();
        win.bound.validation.dirty = true;
    }
    d.app.wb.queued.push("check.safety");
    d.frame();
    assert!(d.app.wb.engineering.safety.is_none());
    let stored = validation_of(d.app.backend.document().unwrap().project(), "Guard");
    assert_eq!(stored.records[0].note, "just before closing");
}

#[test]
fn the_risk_assessment_opens_from_the_check_menu_stores_and_feeds_a_function() {
    use novo_checks::risk::{Hazard, Rating4, assessment};
    use novo_checks::safety::{SafetyFunction, functions};
    assert!(novo_workflow::commands::is_known("check.risk"));
    assert!(crate::app::workbench::app_runs("check.risk"), "greyed");
    assert!(
        novo_workflow::menus::entries("Check")
            .iter()
            .any(|(info, _)| info.id == "check.risk")
    );
    let (_dir, mut d, _) = open();
    assert!(
        d.app
            .store_safety_functions(&[SafetyFunction::new("Guard")])
    );
    d.app.wb.queued.push("check.risk");
    d.frame();
    {
        let win = d.app.wb.engineering.risk.as_mut().unwrap();
        let mut h = Hazard::new("H1", "Pinch at the belt");
        h.before = Rating4 {
            severity: 4,
            exposure: 4,
            occurrence: 3,
            avoidance: 5,
        };
        h.function = Some("Guard".into());
        win.a.hazards.push(h);
        win.dirty = true;
    }
    d.frame();
    d.frame();
    let stored = assessment(d.app.backend.document().unwrap().project());
    assert_eq!(stored.hazards.len(), 1);
    // Typed just before closing is stored as well.
    d.app.wb.engineering.risk.as_mut().unwrap().a.use_limits = "Packing line".into();
    d.app.wb.engineering.risk.as_mut().unwrap().dirty = true;
    d.app.wb.queued.push("check.risk");
    d.frame();
    assert!(d.app.wb.engineering.risk.is_none());
    let project = d.app.backend.document().unwrap().project();
    assert_eq!(assessment(project).use_limits, "Packing line");
    // The hazard writes its required level into the function.
    let funcs = functions(project);
    let mut f = funcs[0].clone();
    let text = novo_checks::risk::apply_to_function(&assessment(project).hazards[0], &mut f);
    assert_eq!(text, "PL e");
    assert_eq!(f.avoidance, "P2");
}

#[test]
fn the_validation_record_reads_the_stored_records_and_exports_a_pdf() {
    use novo_checks::safety::SafetyFunction;
    use novo_checks::validation::{Outcome, Record, Validation, fingerprint};
    let (_dir, mut d, _) = open();
    // Without a safety function nothing is written.
    assert!(d.app.export_safety_validation().is_none());
    let f = SafetyFunction::new("Guard");
    assert!(d.app.store_safety_functions(std::slice::from_ref(&f)));
    assert!(d.app.store_safety_validation(&[Validation {
        function: "Guard".into(),
        start: None,
        records: vec![Record {
            id: "trigger".into(),
            outcome: Outcome::Pass,
            by: "AB".into(),
            date: "2026-12-10".into(),
            measured: "38 ms".into(),
            note: String::new(),
            basis: fingerprint(&f),
        }],
    }]));
    let project = d.app.backend.document().unwrap().project();
    let input = crate::app::safety::validation_ui::report_input(project, "T", None);
    let tests = &input.functions[0].tests;
    assert_eq!(tests[0].status, "Passed");
    assert_eq!(tests[0].by, "AB");
    assert!(tests[1..].iter().all(|t| t.status == "Open"));
    let path = d.app.export_safety_validation().expect("written");
    assert!(std::fs::metadata(path).unwrap().len() > 500);
}

/// A click on a tab of the Safety window is a lesson event, so a step can tick on it
/// (KOP-403: the Safe distance and stop tab).
#[test]
fn a_click_on_the_safety_window_tab_ticks_a_lesson_step() {
    use novo_learn::Files;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let mut files = Files::new();
    files.insert(
        "tracks.toml".into(),
        "[[track]]\nid = \"basics\"\ntitle = \"Basics\"\nsummary = \"x\"\n".into(),
    );
    files.insert(
        "tab/lesson.toml".into(),
        r#"
format = 1
id = "tab"
version = 1
title = "Tab"
summary = "Press the tab."
track = "basics"
project = "@blank"

[[step]]
id = "open"
title = "Open"
text = "Open the safety window."
expect = { command = "check.safety" }

[[step]]
id = "tab"
title = "Tab"
text = "Press the tab."
expect = { clicked = "safety.tab.distance" }

[[step]]
id = "end"
title = "End"
text = "Done."
"#
        .into(),
    );
    d.app.learn.use_files(files);
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::ZERO;
    d.app.start_lesson("tab");
    d.frame();
    d.app.wb.queued.push("check.safety");
    d.frame();
    d.frame();
    d.frame();
    let step = |d: &Drive| {
        d.app
            .learn
            .run
            .as_ref()
            .and_then(|r| r.step())
            .map(|s| s.id.clone())
            .unwrap_or_default()
    };
    assert_eq!(step(&d), "tab");
    let rect = d.app.learn_drawn("safety.tab.distance").unwrap();
    d.pointer_click(rect.center(), false);
    for _ in 0..4 {
        d.frame();
    }
    assert_eq!(
        step(&d),
        "end",
        "the tab click ticked the step and moved on"
    );
}

/// Opens the validation plan of a stored function and the first test, returns the drive.
fn validation_window_open() -> (tempfile::TempDir, Drive) {
    use novo_checks::safety::SafetyFunction;
    let (dir, mut d, _) = open();
    assert!(
        d.app
            .store_safety_functions(&[SafetyFunction::new("Guard")])
    );
    d.app.wb.queued.push("check.safety");
    for _ in 0..4 {
        d.frame();
    }
    for id in ["safety.validation_plan", "safety.test.trigger"] {
        click_anchor(&mut d, id);
    }
    (dir, d)
}

/// Scrolls the window to the control (the way a lesson step does) and clicks it.
fn click_anchor(d: &mut Drive, id: &'static str) {
    for _ in 0..40 {
        if let Some(win) = d.app.wb.engineering.safety.as_mut() {
            win.bound.validation.reveal = Some(id);
        }
        d.frame();
        if d.app
            .wb
            .engineering
            .safety
            .as_ref()
            .is_some_and(|w| w.bound.validation.reveal.is_none())
        {
            break;
        }
    }
    // The scroll the reveal asked for applies one frame later, and an opened section animates.
    for _ in 0..40 {
        d.frame();
    }
    let mut ids = d.app.learn_anchor_ids();
    ids.sort();
    let rect = d
        .app
        .learn_drawn(id)
        .unwrap_or_else(|| panic!("{id} is not drawn; drawn: {ids:?}"));
    d.pointer_click(rect.center(), false);
    for _ in 0..40 {
        d.frame();
    }
}

/// Types `text` as the keyboard does: one text event per frame.
fn type_into_window(d: &mut Drive, text: &str) {
    for ch in text.chars() {
        d.frame_with(vec![eframe::egui::Event::Text(ch.to_string())]);
    }
}

#[test]
fn a_value_typed_right_after_the_click_into_a_record_box_keeps_its_first_character() {
    use novo_checks::validation::validation_of;
    let (_dir, mut d) = validation_window_open();
    // The walk first records a result (the window writes it once the pointer is up), then
    // clicks into the boxes one after the other and types.
    click_anchor(&mut d, "safety.result.pass");
    click_anchor(&mut d, "safety.record_by");
    type_into_window(&mut d, "Audit");
    click_anchor(&mut d, "safety.record_measured");
    type_into_window(&mut d, "480 ms");
    for _ in 0..3 {
        d.frame();
    }
    eprintln!(
        "focused: {:?}; list: {:?}",
        d.ctx.memory(|m| m.focused()),
        d.app
            .wb
            .engineering
            .safety
            .as_ref()
            .unwrap()
            .bound
            .validation
            .list
    );
    let record = d
        .app
        .wb
        .engineering
        .safety
        .as_ref()
        .unwrap()
        .bound
        .validation
        .list[0]
        .records[0]
        .clone();
    assert_eq!(record.by, "Audit");
    assert_eq!(record.measured, "480 ms");
    // Click away, so the edit is written, then read what is stored.
    d.pointer_click(eframe::egui::pos2(5.0, 5.0), false);
    for _ in 0..3 {
        d.frame();
    }
    let stored = validation_of(d.app.backend.document().unwrap().project(), "Guard");
    assert_eq!(stored.records[0].measured, "480 ms");
    assert_eq!(stored.records[0].by, "Audit");
}

/// A keyboard that starts typing in the very frame the mouse button goes up (a fast typist,
/// or a robot) must not lose the first character.
#[test]
fn text_arriving_in_the_frame_of_the_click_is_not_lost() {
    use eframe::egui;
    let (_dir, mut d) = validation_window_open();
    click_anchor(&mut d, "safety.result.pass");
    // Move there, press, then release together with the first characters.
    let rect = d.app.learn_drawn("safety.record_measured").unwrap();
    let at = rect.center();
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    d.frame_with(vec![egui::Event::PointerMoved(at)]);
    d.frame_with(vec![button(true)]);
    d.frame_with(vec![
        button(false),
        egui::Event::Key {
            key: egui::Key::Num4,
            physical_key: Some(egui::Key::Num4),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        },
        egui::Event::Text("4".into()),
    ]);
    type_into_window(&mut d, "80 ms");
    for _ in 0..3 {
        d.frame();
    }
    let record = d
        .app
        .wb
        .engineering
        .safety
        .as_ref()
        .unwrap()
        .bound
        .validation
        .list[0]
        .records[0]
        .clone();
    assert_eq!(record.measured, "480 ms");
}

/// A step that points below the fold scrolls the window once. A person who scrolls on keeps
/// the position (it used to jump back every frame, so clicks landed on other boxes).
#[test]
fn the_safety_window_scrolls_to_the_lesson_target_once_and_not_against_the_person() {
    use eframe::egui;
    let (_dir, mut d) = validation_window_open();
    let target = "safety.record_note";
    d.app
        .wb
        .engineering
        .safety
        .as_mut()
        .unwrap()
        .bound
        .validation
        .reveal = Some(target);
    for _ in 0..30 {
        d.frame();
    }
    // The step is handled: the learn pointer sets `reveal` only when the step changes.
    assert!(
        d.app
            .wb
            .engineering
            .safety
            .as_ref()
            .unwrap()
            .bound
            .validation
            .reveal
            .is_none()
    );
    let y = |d: &Drive| d.app.learn_drawn(target).unwrap().min.y;
    let before = y(&d);
    // The person scrolls away with the wheel and stays there.
    let at = d.app.learn_drawn("safety.record_by").unwrap().center();
    d.frame_with(vec![egui::Event::PointerMoved(at)]);
    d.frame_with(vec![egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, 120.0),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    }]);
    for _ in 0..120 {
        d.frame();
    }
    let moved = y(&d);
    assert!(
        moved > before + 50.0,
        "the wheel moved the content ({before} -> {moved})"
    );
    for _ in 0..120 {
        d.frame();
    }
    assert!(
        (y(&d) - moved).abs() < 1.0,
        "the window jumped back by itself"
    );
}

#[test]
fn a_failed_result_without_a_tester_shows_the_incomplete_record_row() {
    let (_dir, mut d) = validation_window_open();
    click_anchor(&mut d, "safety.result.fail");
    let rec = d
        .app
        .wb
        .engineering
        .safety
        .as_ref()
        .unwrap()
        .bound
        .validation
        .list[0]
        .records[0]
        .clone();
    assert_eq!(
        rec.gaps().len(),
        2,
        "a failed result without By and a reason"
    );
}

/// A robot (or a very fast hand) sends the press, the release and the first characters in one
/// batch: the first character must still land in the box that was clicked.
#[test]
fn text_arriving_with_the_whole_click_in_one_frame_is_kept() {
    use eframe::egui;
    let (_dir, mut d) = validation_window_open();
    click_anchor(&mut d, "safety.result.pass");
    let at = d
        .app
        .learn_drawn("safety.record_measured")
        .unwrap()
        .center();
    d.frame_with(vec![egui::Event::PointerMoved(at)]);
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    d.frame_with(vec![
        button(true),
        button(false),
        egui::Event::Text("4".into()),
    ]);
    type_into_window(&mut d, "80 ms");
    for _ in 0..3 {
        d.frame();
    }
    let record = d
        .app
        .wb
        .engineering
        .safety
        .as_ref()
        .unwrap()
        .bound
        .validation
        .list[0]
        .records[0]
        .clone();
    assert_eq!(record.measured, "480 ms");
}

/// Walk PC2-63: a B10d typed digit by digit into an empty "enter a value" field kept only the
/// first digits (1300000 became 13), because the result line that appears above the field once
/// the rating is complete moved the field and ended the edit.
#[test]
fn a_reliability_value_typed_digit_by_digit_is_kept_whole() {
    use novo_checks::safety::SafetyFunction;
    let (_dir, mut d, _) = open();
    let mut f = SafetyFunction::new("Guard");
    for block in &mut f.blocks {
        for part in block.channel1.iter_mut().chain(block.channel2.iter_mut()) {
            part.value = Some(1_000_000.0);
        }
    }
    // The sensor part has an own value that is not typed yet; the others complete the rating.
    f.blocks[0].channel1[0].value = Some(0.0);
    assert!(d.app.store_safety_functions(&[f]));
    d.app.wb.queued.push("check.safety");
    for _ in 0..4 {
        d.frame();
    }
    click_anchor(&mut d, "safety.sensor.value");
    for ch in "1300000".chars() {
        d.frame_with(vec![eframe::egui::Event::Text(ch.to_string())]);
        let v = d
            .app
            .wb
            .engineering
            .safety
            .as_ref()
            .map(|w| w.bound.list[0].blocks[0].channel1[0].value);
        eprintln!(
            "after {ch}: focused {:?} value {v:?}",
            d.ctx.memory(|m| m.focused())
        );
    }
    for _ in 0..5 {
        d.frame();
    }
    let got = d
        .app
        .wb
        .engineering
        .safety
        .as_ref()
        .map(|w| w.bound.list[0].blocks[0].channel1[0].value);
    assert_eq!(got, Some(Some(1_300_000.0)));
}

/// The other number fields of the window, typed digit by digit, keep every digit too
/// (walk PC2-63 asked to check them all).
#[test]
fn the_other_safety_number_fields_typed_digit_by_digit_are_kept_whole() {
    use novo_checks::safety::SafetyFunction;
    let (_dir, mut d, _) = open();
    let mut f = SafetyFunction::new("Guard");
    for block in &mut f.blocks {
        for part in block.channel1.iter_mut().chain(block.channel2.iter_mut()) {
            part.value = Some(1_000_000.0);
        }
    }
    assert!(d.app.store_safety_functions(&[f]));
    d.app.wb.queued.push("check.safety");
    for _ in 0..4 {
        d.frame();
    }
    let read = |d: &Drive| {
        let w = d.app.wb.engineering.safety.as_ref().expect("window");
        let f = &w.bound.list[0];
        (f.cycle_s, f.blocks[0].dc_percent, f.blocks[0].ccf)
    };
    for (anchor, text) in [
        ("safety.duty.cycle", "1234"),
        ("safety.sensor.dc", "75"),
        ("safety.sensor.ccf", "80"),
    ] {
        click_anchor(&mut d, anchor);
        // Select what is there, the way a person does, then type.
        d.frame_with(vec![eframe::egui::Event::Key {
            key: eframe::egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: eframe::egui::Modifiers::COMMAND,
        }]);
        type_into_window(&mut d, text);
        d.frame_with(vec![eframe::egui::Event::Key {
            key: eframe::egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: eframe::egui::Modifiers::NONE,
        }]);
        for _ in 0..3 {
            d.frame();
        }
        let (cycle, dc, ccf) = read(&d);
        eprintln!("{anchor}: cycle {cycle} dc {dc} ccf {ccf}");
        match anchor {
            "safety.duty.cycle" => assert_eq!(cycle, 1234.0, "{anchor}"),
            "safety.sensor.dc" => assert_eq!(dc, 75.0, "{anchor}"),
            _ => assert_eq!(ccf, 80, "{anchor}"),
        }
    }
}

/// PW-B-322: the power typed in the Inspector is the one the checks read.
#[test]
fn a_motor_power_typed_in_the_inspector_is_checked() {
    let (_dir, mut d, ms) = open();
    let said = |d: &Drive| {
        novo_checks::check(d.app.backend.document().unwrap().project())
            .into_iter()
            .map(|p| p.message)
            .collect::<std::collections::BTreeSet<_>>()
    };
    d.app.set_device_input(ms.f2, "setting_min_a", "4");
    d.app.set_device_input(ms.f2, "setting_max_a", "6");
    d.frame();
    let before = said(&d);

    d.app.set_device_input(ms.m1, "power_kw", "15");
    d.frame();
    let typed: Vec<String> = said(&d).difference(&before).cloned().collect();
    assert!(typed.iter().any(|m| m.contains("-F2")), "{typed:#?}");

    // A project saved with the older field reads the same, and typing replaces it.
    let doc = d.app.backend.document_mut().unwrap();
    doc.transact("Older field", |tx| {
        tx.set_property(ms.m1, "power_kw", Some(2.2.into()))?;
        tx.set_property(ms.m1, "power_w", Some(15000.0.into()))
    })
    .unwrap();
    let older: Vec<String> = said(&d).difference(&before).cloned().collect();
    assert_eq!(older, typed);
    d.app.set_device_input(ms.m1, "power_kw", "2.2");
    assert_eq!(said(&d), before);
    // A full-load current typed on the motor is checked the same way.
    d.app.set_device_input(ms.m1, "flc_a", "28");
    d.frame();
    let amps: Vec<String> = said(&d).difference(&before).cloned().collect();
    assert!(amps.iter().any(|m| m.contains("-F2")), "{amps:#?}");
    let project = d.app.backend.document().unwrap().project();
    assert!(
        !project
            .device(ms.m1)
            .unwrap()
            .properties
            .contains_key("power_w")
    );
}

/// PW-B-322: a lamp keeps its power in watts, which is what the simulation reads.
#[test]
fn a_lamp_power_typed_in_the_inspector_reaches_the_simulation() {
    use novo_core::{DeviceTag, Endpoint, Pin, Placement, Point, SymbolRole};
    let (_dir, mut d, _) = open();
    let (h1, lamp) = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("Lamp", |tx| {
            let page = tx.add_page("99")?;
            let (_, supply) = tx.add_potential_system(
                "24 V lamp",
                novo_core::PotentialSet::Dc { voltage: 24.0 },
                None,
                "",
            )?;
            let h1 = tx.add_device(DeviceTag::parse("=A1-H9").unwrap(), "Lamp")?;
            let role = SymbolRole::Device {
                device: h1,
                main: true,
            };
            let pins = vec![Pin::new("X1", 0.0, 0.0), Pin::new("X2", 0.0, 8.0)];
            let lamp = tx.place_symbol(
                page,
                "iec/signalling/lamp",
                Placement::at(Point::new(80.0, 80.0)),
                pins,
                role,
            )?;
            for (i, &potential) in supply.iter().take(2).enumerate() {
                let feed = tx.place_symbol(
                    page,
                    "t/feed",
                    Placement::at(Point::new(40.0, 80.0 + 8.0 * i as f64)),
                    vec![Pin::new("1", 0.0, 0.0)],
                    SymbolRole::PotentialFeed { potential },
                )?;
                tx.connect(Endpoint::pin(feed, 0), Endpoint::pin(lamp, i as u16))?;
            }
            Ok((h1, lamp))
        })
        .unwrap()
        .0;
    let drawn = |d: &Drive| {
        let project = d.app.backend.document().unwrap().project();
        let netlist = novo_core::Netlist::build(project);
        novo_sim::network::analyse(project, &netlist, &novo_sim::PoleState::all_open())
            .load(lamp)
            .map(|l| l.power_w)
    };
    d.app.set_device_input(h1, "power_w", "4.8");
    d.frame();
    let watts = drawn(&d).expect("the lamp is simulated");
    assert!((watts - 4.8).abs() < 0.01, "{watts}");
}
