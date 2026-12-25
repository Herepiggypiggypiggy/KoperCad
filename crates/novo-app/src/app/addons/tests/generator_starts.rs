//! Every generator's default result, run in the simulation: something has to start.
//!
//! A generated project can pass every drawing check and still do nothing when it is run (a
//! contact the wrong way round holds a fault latched). So each one is run: the hand devices are
//! operated (buttons pressed and held, selectors turned, sensors made), and a motor has to run; a
//! project without a motor has to pull a coil in or light a lamp.

use std::collections::{BTreeMap, BTreeSet};

use novo_addons::kit_content::generators::GENERATORS;
use novo_core::{PotentialKind, Project, SymbolInstance};
use novo_sim::walkthrough::{Action, Check, MotorIs, NetIs, Step, Verdict, Walkthrough, run};
use serde_json::{Value, json};

use crate::app::gate1_tests::Drive;

/// The rows a generator that draws from a table needs, since it cannot draw an empty one.
fn rows_for(id: &str, dir: &std::path::Path) -> BTreeMap<String, Value> {
    let mut params = BTreeMap::new();
    if id == "generate.plc_io_import" {
        let file = dir.join("io.csv");
        std::fs::write(&file, "Tag;Description;Type\nS1;Limit;DI\nY1;Valve;DQ\n").unwrap();
        params.insert("file".into(), json!(file.display().to_string()));
        return params;
    }
    if id == "generate.mcc_lineup_import" {
        // A schedule file to read the feeders from.
        let file = dir.join("schedule.csv");
        std::fs::write(
            &file,
            "Section;Feeder;Starter;Motor kW;Cable m\n;Fan;Direct on line;4;20\n",
        )
        .unwrap();
        params.insert("file".to_owned(), json!(file.to_string_lossy()));
        return params;
    }
    let (key, row) = match id {
        "generate.mcc_lineup" => (
            "feeders",
            json!({"name": "Fan", "count": 1, "power_kw": 4.0, "starter": "dol",
                   "control": "local", "length_m": 20.0}),
        ),
        "generate.board_from_room_list" => (
            "rooms",
            json!({"name": "Living room", "kind": "sockets", "power_w": 2300.0, "count": 1,
                   "length_m": 15.0}),
        ),
        // No end-of-belt sensor: there a sensor made means the belt is full and stops it, the
        // opposite of the float and level sensors this test makes to start the other plants.
        "generate.conveyor_line" => (
            "belts",
            json!({"name": "Belt", "length_m": 6.0, "width_mm": 500.0, "speed_m_s": 0.5,
                   "load_kg_m": 15.0, "incline_deg": 0.0, "support": "rollers",
                   "drive": "auto", "motor_kw": 0.0, "sensor": false, "cable_m": 12.0}),
        ),
        "generate.plc_station" => (
            "signals",
            json!({"name": "Limit", "kind": "di_no", "count": 3}),
        ),
        "generate.plc_analog_loops" => ("loops", json!({"name": "Level"})),
        _ => return params,
    };
    params.insert(key.to_owned(), json!([row]));
    params
}

/// Whether a person, or the plant, moves this symbol: a button, a selector or a sensor that is
/// open at rest. A stop button and an emergency stop are left alone.
fn starts_something(symbol: &SymbolInstance) -> bool {
    let path = &symbol.symbol.0;
    let name = path.rsplit('/').next().unwrap_or_default();
    (path.contains("/operators/") || path.contains("/sensors/"))
        && !name.ends_with("_nc")
        && !name.contains("emergency")
}

fn tag(project: &Project, symbol: &SymbolInstance) -> Option<String> {
    Some(project.device(symbol.device()?)?.tag.to_string())
}

/// The generators whose result draws no mains supply: a starting template leaves the incoming
/// supply to the project, so nothing in it can run yet. A generator not listed here has to run.
const NO_SUPPLY: [&str; 4] = [
    "generate.crane_project",
    "generate.crane_std",
    "generate.crane_configured",
    "generate.plant_project",
];

/// Generators that draw signal inputs only: there is nothing in them to switch on or run.
const NOTHING_TO_START: [&str; 1] = ["generate.plc_analog_loops"];

/// The generators whose plant starts in a sequence (a reset, or a controller that goes through its
/// states), so no single switch starts it: the devices to operate, with the time in seconds. Every
/// motor of such a plant has to run at some moment, not just one.
fn start_sequence(id: &str) -> Option<&'static [(f64, &'static str, bool)]> {
    match id {
        "generate.ventilation_unit" => Some(&[
            (0.0, "=AH+CAB-S111", true),
            (0.0, "=AH+CAB-S121", true),
            (0.0, "=AH+FLD-B1", true),
            (0.0, "=AH+FLD-B2", true),
            (0.0, "=AH+FLD-B3", true),
            (0.0, "=AH+FLD-B4", true),
            (0.0, "=AH+CAB-S90", true),
            (0.5, "=AH+CAB-S91", true),
            (1.0, "=AH+CAB-S91", false),
        ]),
        // Service runs the dosing pumps; a backwash by hand runs the backwash pump.
        "generate.water_treatment" => Some(&[
            (0.0, "=WT+CAB-S112", true),
            (0.0, "=WT+CAB-S122", true),
            (0.0, "=WT+CAB-S132", true),
            (0.0, "=WT+FLD-B1", true),
            (0.0, "=WT+FLD-B3", true),
            (0.0, "=WT+FLD-B4", true),
            (0.5, "=WT+CAB-S90", true),
            (4.0, "=WT+CAB-S92", true),
            (4.5, "=WT+CAB-S92", false),
        ]),
        _ => None,
    }
}

/// The motors that never run while `sequence` is worked through.
fn motors_that_stay_off(project: &Project, sequence: &[(f64, &str, bool)]) -> Vec<String> {
    let mut steps: Vec<Step> = sequence
        .iter()
        .map(|(t, device, operated)| Step {
            t: *t,
            action: Action::Operate {
                device: (*device).to_owned(),
                pin: None,
                operated: *operated,
            },
            note: String::new(),
        })
        .collect();
    let motors: BTreeSet<String> = project
        .symbols()
        .filter(|s| novo_sim::is_motor(s))
        .filter_map(|s| tag(project, s))
        .collect();
    assert!(!motors.is_empty());
    for t in [3.0, 15.0] {
        steps.extend(motors.iter().map(|device| Step {
            t,
            action: Action::Expect {
                check: Check::Motor {
                    device: device.clone(),
                    is: MotorIs::Running,
                },
            },
            note: device.clone(),
        }));
    }
    steps.sort_by(|a, b| a.t.total_cmp(&b.t));
    let walk = Walkthrough {
        format: 1,
        name: "starts".into(),
        description: String::new(),
        tail: 0.5,
        steps,
    };
    let result = run(project, &walk);
    let ran = |motor: &String| {
        walk.steps
            .iter()
            .zip(&result.steps)
            .any(|(step, got)| step.note == *motor && got.verdict == Verdict::Pass)
    };
    motors.iter().filter(|m| !ran(m)).cloned().collect()
}

/// Whether the drawing brings a supply in: a line or positive potential that no transformer or
/// power supply in the drawing makes.
fn has_supply(project: &Project) -> bool {
    project.potentials().any(|p| {
        matches!(p.kind, PotentialKind::Line | PotentialKind::DcPositive)
            && !p.properties.contains_key("source.pin")
    })
}

fn sensors_of(project: &Project) -> BTreeSet<String> {
    project
        .symbols()
        .filter(|s| starts_something(s) && s.symbol.0.contains("/sensors/"))
        .filter_map(|s| tag(project, s))
        .collect()
}

/// The hand devices of each way to start the plant: each selector switch on its own with the
/// sensors (so a hand position cannot hide an automatic one that does nothing), or, without
/// selectors, every button and sensor at once.
fn ways_to_start(project: &Project, sensors: &BTreeSet<String>) -> Vec<(String, BTreeSet<String>)> {
    let mut selectors = BTreeSet::new();
    let mut buttons = BTreeSet::new();
    for s in project.symbols().filter(|s| starts_something(s)) {
        let Some(device) = tag(project, s) else {
            continue;
        };
        let path = s.symbol.0.as_str();
        if sensors.contains(&device) {
            continue;
        }
        if path.contains("selector") {
            selectors.insert(device);
        } else {
            buttons.insert(device);
        }
    }
    if selectors.is_empty() {
        let all = sensors.iter().cloned().chain(buttons).collect();
        return vec![("every button and sensor".to_owned(), all)];
    }
    selectors
        .into_iter()
        .map(|one| {
            let mut hands = sensors.clone();
            hands.insert(one.clone());
            (one, hands)
        })
        .collect()
}

/// Operates `hands`, then asks what runs: the motors, or, in a project without motors, the coils,
/// lamps, loads and PLC inputs. Returns what runs and how much was asked about.
fn what_runs(
    project: &Project,
    hands: BTreeSet<String>,
    sensors: &BTreeSet<String>,
) -> (Vec<String>, usize) {
    let at = |t: f64, device: &String, operated: bool| Step {
        t,
        action: Action::Operate {
            device: device.clone(),
            pin: None,
            operated,
        },
        note: String::new(),
    };
    // Everything on, then the sensors once more: two pumps that take turns lead on the second
    // filling, so one of them alone runs only then.
    let mut steps: Vec<Step> = hands.iter().map(|d| at(0.5, d, true)).collect();
    steps.extend(sensors.iter().map(|d| at(1.5, d, false)));
    steps.extend(sensors.iter().map(|d| at(2.0, d, true)));
    let has_motor = project.symbols().any(novo_sim::is_motor);
    let mut seen = BTreeSet::new();
    for s in project.symbols() {
        let Some(device) = tag(project, s) else {
            continue;
        };
        let path = s.symbol.0.as_str();
        let live = |pin: &str| Check::Net {
            at: format!("{device}:{pin}"),
            is: NetIs::Live,
        };
        let check = if has_motor {
            novo_sim::is_motor(s).then(|| Check::Motor {
                device: device.clone(),
                is: MotorIs::Running,
            })
        } else if novo_sim::is_coil(s) {
            Some(Check::Coil {
                device: device.clone(),
                on: true,
            })
        } else if novo_sim::is_lamp(s) {
            Some(Check::Lamp {
                device: device.clone(),
                lit: true,
            })
        } else if path.contains("/loads/") || path.ends_with("/plc/digital_input") {
            s.pins.first().map(|p| live(&p.name))
        } else {
            None
        };
        if let Some(check) = check
            && seen.insert(format!("{check:?}"))
        {
            // Asked after each filling.
            for t in [1.4, 3.0] {
                steps.push(Step {
                    t,
                    action: Action::Expect {
                        check: check.clone(),
                    },
                    note: String::new(),
                });
            }
        }
    }
    steps.sort_by(|a, b| a.t.total_cmp(&b.t));
    let walk = Walkthrough {
        format: 1,
        name: "starts".into(),
        description: String::new(),
        tail: 0.5,
        steps,
    };
    let running: BTreeSet<String> = run(project, &walk)
        .steps
        .iter()
        .filter(|s| s.verdict == Verdict::Pass)
        .map(|s| s.label.clone())
        .collect();
    (running.into_iter().collect(), seen.len())
}

#[test]
fn every_generators_default_result_starts_something() {
    let mut said = Vec::new();
    for spec in GENERATORS.iter().filter(|s| s.opens_project) {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.app
            .run_generator(spec.id, &rows_for(spec.id, dir.path()), "test");
        d.frame();
        let Some(doc) = d.app.backend.document() else {
            said.push(format!("{}: no project", spec.id));
            continue;
        };
        let project = doc.project();
        if NO_SUPPLY.contains(&spec.id) {
            // Once one of these draws a supply, it has to run like the others.
            if has_supply(project) {
                said.push(format!(
                    "{}: has a supply now, take it off NO_SUPPLY",
                    spec.id
                ));
            }
            continue;
        }
        assert!(has_supply(project), "{}: no supply drawn", spec.id);
        let sensors = sensors_of(project);
        if NOTHING_TO_START.contains(&spec.id) {
            // Once it draws something that switches, it has to run like the others.
            for (_, hands) in ways_to_start(project, &sensors) {
                if what_runs(project, hands, &sensors).1 > 0 {
                    said.push(format!(
                        "{}: has something to start now, take it off NOTHING_TO_START",
                        spec.id
                    ));
                }
            }
            continue;
        }
        if let Some(sequence) = start_sequence(spec.id) {
            for motor in motors_that_stay_off(project, sequence) {
                said.push(format!("{}: {motor} never runs", spec.id));
            }
            continue;
        }
        for (way, hands) in ways_to_start(project, &sensors) {
            let (running, total) = what_runs(project, hands, &sensors);
            println!(
                "{} ({way}): {} of {total} {running:?}",
                spec.id,
                running.len()
            );
            if running.is_empty() {
                said.push(format!("{} ({way}): nothing of {total} runs", spec.id));
            }
        }
    }
    assert!(said.is_empty(), "{said:#?}");
}
