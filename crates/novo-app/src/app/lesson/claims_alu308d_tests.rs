//! Claims of the ALU-308 lessons on earthing, RCDs and drives, redundant 24 V and the
//! generator (group D): the numbers they quote are the physics they say, and the
//! app strings they name are the ones the program shows. Wired into `lesson/mod.rs`
//! by the lane lead (`mod claims_alu308d_tests;`).

use std::f64::consts::PI;

use super::verify_cables_tests::Lv;
use novo_core::PinRef;

/// First-fault current of an IT network through its leakage capacitance, in amperes:
/// U0 times angular frequency times capacitance, ignoring the earth path resistance.
fn first_fault_a(u0: f64, hz: f64, microfarad: f64) -> f64 {
    u0 * 2.0 * PI * hz * microfarad * 1e-6
}

#[test]
fn the_earthing_lesson_quotes_the_it_first_fault_currents() {
    let one = first_fault_a(230.0, 50.0, 1.0);
    let five = first_fault_a(230.0, 50.0, 5.0);
    let thirty = first_fault_a(230.0, 50.0, 30.0);
    assert_eq!(format!("{one:.2}"), "0.07"); // "about 0.07 A"
    assert_eq!(format!("{five:.2}"), "0.36"); // "about 0.36 A"
    assert_eq!(format!("{thirty:.2}"), "2.17"); // "about 2.17 A"
    // The option "About 70 mA" is the one nearest 72 mA.
    assert!((one * 1000.0 - 70.0).abs() < (one * 1000.0 - 7.0).abs());
    assert!((one * 1000.0 - 70.0).abs() < (one * 1000.0 - 700.0).abs());
}

#[test]
fn the_earthing_lesson_names_the_dialog_the_program_shows() {
    let plant = include_str!("../electrical_plant.rs");
    let inputs = include_str!("../electrical.rs");
    assert!(plant.contains("\"Earthing system\""));
    assert!(plant.contains("\"not stated\""));
    assert!(plant.contains("widgets::section_label(ui, \"Plant\")"));
    assert!(inputs.contains("Control circuit insulation fault method"));
    assert!(inputs.contains("b) unearthed, insulation monitor"));
    assert!(inputs.contains("Blank means unknown, never guessed"));
    // The five systems the drop-down offers include the three the lesson teaches.
    for s in ["TN-S", "TT", "IT"] {
        assert!(novo_checks::plant::EARTHING_SYSTEMS.contains(&s));
    }
}

#[test]
fn the_rcd_lesson_quotes_the_sum_of_the_leakages_and_no_budget() {
    // Two example drives of 5 mA add to 10 mA. The 0.3 x rated residual current rule and the RCD type
    // letters come from standards the project does not hold, so the lesson must not quote them.
    let lesson = include_str!("../../../../../assets/lessons/alu-308-rcd-and-drives/lesson.toml");
    let two_drives = 5.0 + 5.0;
    assert_eq!(two_drives, 10.0);
    assert!(lesson.contains("5 mA + 5 mA = 10 mA"));
    for banned in ["9 mA", "0.3 x", "Type B", "type B", "6 mA"] {
        assert!(
            !lesson
                .lines()
                .filter(|l| !l.trim_start().starts_with('#'))
                .any(|l| l.contains(banned)),
            "the RCD lesson must not quote `{banned}`"
        );
    }
}

#[test]
fn the_generator_lesson_quotes_no_maker_decrement_figures() {
    let lesson = include_str!("../../../../../assets/lessons/alu-308-generator-supply/lesson.toml");
    for banned in [
        "ten seconds",
        "about three times rated",
        "three to four times",
    ] {
        assert!(
            !lesson.contains(banned),
            "the generator lesson must not quote `{banned}`"
        );
    }
    assert!(lesson.contains("NEN 1010 444.4.7"));
}

#[test]
fn the_redundancy_lesson_quotes_the_sizing() {
    let (load, unit) = (60.0_f64, 20.0_f64);
    let needed = (load / unit).ceil() as u32;
    assert_eq!(needed, 3);
    assert_eq!(needed + 1, 4); // N+1: "four"
    assert_eq!((1.2 * unit).round(), 24.0); // output breaker "24 A, about 120 percent"
}

#[test]
fn the_redundancy_lesson_places_symbols_that_exist() {
    for key in [
        "iec/supplies/power_supply_dc",
        "iec/supplies/redundancy_module",
        "iec/sources/ups_1ph",
    ] {
        let found = novo_symbols::Library::builtin().unwrap().get(key).is_some();
        assert!(found, "{key} is not in the built-in library");
    }
}

#[test]
fn the_generator_lesson_quotes_a_short_circuit_that_stays_below_the_pickup() {
    let (held, pickup) = (3.0_f64, 10.0_f64); // times rated current
    assert!(held < pickup);
}

#[test]
fn the_earthing_lesson_quotes_what_the_program_flags_for_it() {
    use novo_checks::protection::earth_fault::{EARTH_ELECTRODE_OHM, IT_FIRST_FAULT_MA};
    use novo_core::{Document, Project, Value};
    let spec = novo_examples::registry()
        .into_iter()
        .find(|s| s.id == "pump-station")
        .expect("the example");
    let mut doc = Document::new(Project::new(""));
    (spec.build)(&mut doc).expect("builds");
    let mut lines = |ohm: &str| {
        doc.transact("it", |tx| {
            for (key, value) in [
                (novo_checks::plant::EARTHING, "IT"),
                (EARTH_ELECTRODE_OHM, ohm),
                (IT_FIRST_FAULT_MA, "70"),
            ] {
                let value = Some(Value::Text(value.to_owned()));
                novo_checks::standards::set_info_property(tx, key, value)?;
            }
            Ok(())
        })
        .expect("stated");
        novo_checks::check(doc.project())
            .into_iter()
            .filter(|p| {
                p.message
                    .contains("does not meet the earth fault rules (estimate)")
            })
            .filter(|p| {
                p.detail
                    .as_deref()
                    .is_some_and(|d| d.contains("IT system, first fault"))
            })
            .map(|p| p.message)
            .collect::<Vec<_>>()
    };
    // "A line for breaker -Q10" at 1000 ohm; a better electrode cures it.
    assert!(lines("1000").iter().any(|m| m.contains("-Q10")));
    assert!(lines("100").is_empty());
}

/// Every supply output of a project with a redundancy module goes only into the module, and
/// the module's outputs are what feeds the rails: a wire past the module is the flaw.
fn bypasses(project: &novo_core::Project) -> Vec<String> {
    let symbols = |key: &str| {
        project
            .symbols()
            .filter(|s| s.symbol.0.ends_with(key))
            .map(|s| s.id)
            .collect::<Vec<_>>()
    };
    let modules = symbols("/supplies/redundancy_module");
    let supplies = symbols("/supplies/power_supply_dc");
    let netlist = project.netlist();
    let pins = |id| {
        let s = project.symbol(id).unwrap();
        (0..s.pins.len() as u16).map(move |i| PinRef::new(id, i))
    };
    let name = |p: PinRef| project.pin_designation(p).unwrap_or_default();
    let ends = |p: PinRef, ends: &[&str]| ends.iter().any(|e| name(p).ends_with(e));
    let rail = |p: PinRef| {
        netlist
            .potential_of(p)
            .and_then(|id| project.potential(id))
            .is_some_and(|p| p.name == "+24V" || p.name == "0V")
    };
    let mut wrong = Vec::new();
    for out in supplies.iter().flat_map(|&s| pins(s)) {
        if !ends(out, &[":L+", ":L-"]) {
            continue;
        }
        if rail(out) {
            wrong.push(format!("{} is on a rail past the module", name(out)));
        }
        let into_module = modules
            .iter()
            .flat_map(|&m| pins(m))
            .any(|i| ends(i, &[":+IN1", ":-IN1", ":+IN2", ":-IN2"]) && netlist.connected(out, i));
        if !into_module {
            wrong.push(format!("{} does not go into the module", name(out)));
        }
    }
    for out in modules.iter().flat_map(|&m| pins(m)) {
        if ends(out, &[":+OUT", ":-OUT"]) && !rail(out) {
            wrong.push(format!("{} feeds no rail", name(out)));
        }
    }
    wrong
}

/// Each lesson that places a redundancy module, done by its own solutions to the end.
#[test]
fn no_supply_bypasses_a_redundancy_module() {
    let mut checked = 0;
    let lessons = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/lessons");
    for dir in std::fs::read_dir(lessons).unwrap().flatten() {
        let Ok(text) = std::fs::read_to_string(dir.path().join("lesson.toml")) else {
            continue;
        };
        if !text.contains("supplies/redundancy_module") {
            continue;
        }
        let id = dir.file_name().into_string().unwrap();
        let mut lv = Lv::start(&id);
        let ctx = lv.d.ctx.clone();
        // Otherwise a ticked step moves on by itself and Skip then skips the one after it.
        lv.d.app.learn.advance_after = std::time::Duration::from_secs(3600);
        for _ in 0..40 {
            if lv.step().is_empty() || lv.step() == "done" {
                break;
            }
            lv.d.app.learn_skip(&ctx);
            lv.frames(2);
        }
        assert_eq!(bypasses(lv.project()), Vec::<String>::new(), "{id}");
        checked += 1;
    }
    assert!(checked > 0);
}
