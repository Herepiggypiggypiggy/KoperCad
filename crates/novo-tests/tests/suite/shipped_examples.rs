//! The checks that run over every shipped example, over one build of each. They were separate tests
//! that each built every example again (nextest runs one process per test).

use novo_core::{Document, Project};

/// One shipped example, built.
pub struct Shipped {
    pub id: &'static str,
    pub cabinet: Option<&'static str>,
    project: Project,
}

impl Shipped {
    /// A document of its own to read or to change.
    pub fn document(&self) -> Document {
        Document::new(self.project.clone())
    }

    pub fn project(&self) -> &Project {
        &self.project
    }
}

/// Every shipped example, built once in this process, a few at a time.
pub fn examples() -> &'static [Shipped] {
    static BUILT: std::sync::LazyLock<Vec<Shipped>> = std::sync::LazyLock::new(build_all);
    &BUILT
}

fn build_all() -> Vec<Shipped> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let specs = novo_examples::all_examples(&root);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let slots: Vec<std::sync::Mutex<Option<Shipped>>> =
        specs.iter().map(|_| std::sync::Mutex::new(None)).collect();
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get().min(4));
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let Some(spec) = specs.get(i) else { break };
                    let mut doc = Document::new(Project::new(""));
                    (spec.build)(&mut doc).unwrap_or_else(|e| panic!("{}: {e}", spec.id));
                    *slots[i].lock().unwrap() = Some(Shipped {
                        id: spec.id,
                        cabinet: spec.cabinet,
                        project: doc.project().clone(),
                    });
                }
            });
        }
    });
    slots
        .into_iter()
        .map(|s| s.into_inner().unwrap().expect("every example was built"))
        .collect()
}

#[test]
fn every_shipped_example_passes_its_routing_and_3d_checks() {
    use crate::wire_geometry_3d as three_d;
    use crate::{example_cabinet_clean as clean, route_through_ducts as ducts};
    let checks: &[(&str, fn())] = &[
        (
            "drawn_lanes_of_every_example_cabinet_stay_inside_the_ducts",
            ducts::drawn_lanes_of_every_example_cabinet_stay_inside_the_ducts,
        ),
        (
            "example_cabinet_routes_stay_in_the_ducts_and_clear_of_devices",
            ducts::example_cabinet_routes_stay_in_the_ducts_and_clear_of_devices,
        ),
        (
            "no_example_gets_more_unconnected_wires",
            clean::no_example_gets_more_unconnected_wires,
        ),
        (
            "every_cable_entry_is_on_a_plate_edge_and_no_wire_leaves_the_plate",
            clean::every_cable_entry_is_on_a_plate_edge_and_no_wire_leaves_the_plate,
        ),
        (
            "a_wire_leaves_the_plate_in_3d_only_at_its_cable_entry",
            clean::a_wire_leaves_the_plate_in_3d_only_at_its_cable_entry,
        ),
        (
            "every_wire_segment_is_straight_along_an_axis",
            three_d::every_wire_segment_is_straight_along_an_axis,
        ),
        (
            "no_wire_runs_past_its_terminals_and_ducts_and_none_hangs_in_free_air",
            three_d::no_wire_runs_past_its_terminals_and_ducts_and_none_hangs_in_free_air,
        ),
        (
            "every_cable_entry_has_a_marker_where_its_wires_end",
            three_d::every_cable_entry_has_a_marker_where_its_wires_end,
        ),
        (
            "no_wire_starts_and_ends_on_one_spot",
            three_d::no_wire_starts_and_ends_on_one_spot,
        ),
    ];
    let failed: Vec<&str> = checks
        .iter()
        .filter(|(_, check)| std::panic::catch_unwind(check).is_err())
        .map(|(name, _)| *name)
        .collect();
    assert!(failed.is_empty(), "failed (messages above): {failed:?}");
}

/// Examples where a motor is meant to run again by itself, and say so. Keep this short.
const RESTARTS_ON_PURPOSE: &[(&str, &str)] = &[];

/// After a stop button, an emergency stop, a breaker or overload trip, or the return of the supply, no motor of a
/// shipped example runs again until somebody starts it.
#[test]
fn no_shipped_example_restarts_a_motor_by_itself() {
    let mut failures = Vec::new();
    for example in examples() {
        if RESTARTS_ON_PURPOSE.iter().any(|(id, _)| *id == example.id) {
            continue;
        }
        failures.extend(
            restarts(example.project(), StartButton::LetGo)
                .into_iter()
                .map(|f| format!("{}: {f}", example.id)),
        );
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// These examples have an emergency stop or a moving part people stand at, so they also ignore a start button that is kept pressed
/// or has a stuck contact: the motor waits until the button has been let go and pressed again. The
/// other examples are plain start/stop circuits.
const KEPT_PRESSED_IS_NO_START: &[&str] = &[
    "pump-station",
    "estop-machine",
    "hoist-basic",
    "roller-door",
    "site-plant",
    "template-motor-control-centre",
];

#[test]
fn a_start_button_kept_pressed_or_stuck_starts_nothing_again() {
    let mut failures = Vec::new();
    for example in examples() {
        if !KEPT_PRESSED_IS_NO_START.contains(&example.id) {
            continue;
        }
        for start in [StartButton::Held, StartButton::Stuck] {
            failures.extend(
                restarts(example.project(), start)
                    .into_iter()
                    .map(|f| format!("{} ({start:?}): {f}", example.id)),
            );
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The control centre template with reversing feeders is not a shipped example, so the loop above
/// does not build it.
#[test]
fn a_reversing_control_centre_starts_nothing_again_either() {
    use novo_examples::gallery::template::plants::{Plant, PlantOptions, build_plant_template_on};
    let mut options = PlantOptions::new(Plant::ControlCentre);
    options.extra = true;
    let mut doc = novo_core::Document::new(novo_core::Project::new(""));
    build_plant_template_on(&mut doc, "2026-01-01", options).expect("template");
    let failures: Vec<String> = [StartButton::Held, StartButton::Stuck]
        .into_iter()
        .flat_map(|start| {
            restarts(doc.project(), start)
                .into_iter()
                .map(move |f| format!("({start:?}): {f}"))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// What the person does with the start buttons.
#[derive(Debug, Clone, Copy, PartialEq)]
enum StartButton {
    /// Presses and lets go.
    LetGo,
    /// Starts, then presses again and never lets go.
    Held,
    /// A contact that is closed from the beginning, before any reset.
    Stuck,
}

/// The motors of a project that run again after something is switched off and back on (or, with a
/// stuck start button, that run at all).
fn restarts(project: &Project, how: StartButton) -> Vec<String> {
    use novo_sim::walkthrough::{Action, Check, MotorIs, Step, Verdict, Walkthrough, run};
    let mut motors = Vec::new();
    // Push buttons that start or reset, switches left on, and everything that switches off.
    let (mut pushed, mut held, mut trips) = (Vec::new(), Vec::new(), Vec::new());
    let mut resets = Vec::new();
    for d in project.devices() {
        let tag = d.tag.to_string();
        let symbols = project.symbols_of_device(d.id);
        let has = |part: &str| symbols.iter().any(|s| s.symbol.0.contains(part));
        if has("/motors/") {
            motors.push(tag);
        } else if has("operators/pushbutton_no") {
            if d.description.to_lowercase().contains("reset") {
                resets.push(tag);
            } else {
                pushed.push(tag);
            }
        } else if has("operators/selector_no") || has("operators/keyswitch_no") {
            held.push(tag);
        } else if has("operators/pushbutton_nc") {
            trips.push((tag, "stop button"));
        } else if has("emergency_stop") {
            trips.push((tag, "emergency stop"));
        } else if has("switch_disconnector") {
            trips.push((tag, "main switch"));
        } else if has("motor_protection") || has("overload") {
            trips.push((tag, "motor protection"));
        } else if has("/protection/") {
            trips.push((tag, "breaker"));
        }
    }
    if motors.is_empty() {
        return Vec::new();
    }
    let operate = |t: f64, device: &str, operated: bool| Step {
        t,
        action: Action::Operate {
            device: device.into(),
            pin: None,
            operated,
        },
        note: String::new(),
    };
    let stopped = |t: f64, device: &str| Step {
        t,
        action: Action::Expect {
            check: Check::Motor {
                device: device.into(),
                is: MotorIs::Stopped,
            },
        },
        note: device.into(),
    };
    // A machine whose only button is its reset is started with it.
    if pushed.is_empty() {
        pushed = std::mem::take(&mut resets);
    }
    // Switches on, then reset and start, twice.
    let mut start: Vec<Step> = held.iter().map(|s| operate(0.5, s, true)).collect();
    if how == StartButton::Stuck {
        // Closed before the supply is there: the contact closes, then everything is switched off
        // and on.
        start.extend(pushed.iter().map(|b| operate(0.05, b, true)));
        start.extend(trips.iter().map(|t| operate(0.1, &t.0, true)));
        start.extend(trips.iter().map(|t| operate(0.15, &t.0, false)));
    }
    for at in [0.2, 1.0] {
        start.extend(resets.iter().map(|b| operate(at, b, true)));
        start.extend(resets.iter().map(|b| operate(at + 0.1, b, false)));
        if how != StartButton::Stuck {
            start.extend(pushed.iter().map(|b| operate(at + 0.3, b, true)));
            start.extend(pushed.iter().map(|b| operate(at + 0.5, b, false)));
        }
    }
    // Kept down while the machine runs, so it is already down when something is switched off.
    if how == StartButton::Held {
        start.extend(pushed.iter().map(|b| operate(1.7, b, true)));
    }
    let ran_at = 2.0;
    let walk = |steps: Vec<Step>| {
        let walkthrough = Walkthrough {
            format: 1,
            name: "restart".into(),
            description: String::new(),
            tail: 0.5,
            steps,
        };
        run(project, &walkthrough)
            .steps
            .into_iter()
            .filter(|s| s.verdict == Verdict::Fail)
            .collect::<Vec<_>>()
    };
    let mut steps = start.clone();
    steps.extend(motors.iter().map(|m| stopped(ran_at, m)));
    if how == StartButton::Stuck {
        return walk(steps)
            .into_iter()
            .map(|s| format!("{} runs with the start contact stuck closed", s.note))
            .collect();
    }
    // A motor that the check "stopped" fails for is running.
    let running: Vec<String> = walk(steps).into_iter().map(|s| s.note).collect();
    if running.is_empty() {
        return match how {
            StartButton::Held => vec!["no motor ran, so nothing was checked".into()],
            _ => Vec::new(),
        };
    }
    // Everything of one kind is switched off and on together: a motor that restarts after its own
    // breaker, its supply or an emergency stop shows all the same, and a plant of hundreds of
    // motors takes four simulations instead of hundreds.
    let kind = |tag: &String| trips.iter().find(|t| &t.0 == tag).map(|t| t.1);
    let failures: Vec<String> = [
        "stop button",
        "emergency stop",
        "breaker",
        "motor protection",
        "main switch",
    ]
    .into_iter()
    .filter_map(|of| {
        let group: Vec<&String> = trips
            .iter()
            .map(|t| &t.0)
            .filter(|t| kind(t) == Some(of))
            .collect();
        if group.is_empty() {
            return None;
        }
        let mut steps = start.clone();
        steps.extend(group.iter().map(|t| operate(ran_at + 0.2, t, true)));
        // Those that never stopped are not restarts: only the ones that had stopped count.
        steps.extend(running.iter().map(|m| stopped(ran_at + 1.0, m)));
        steps.extend(group.iter().map(|t| operate(ran_at + 1.2, t, false)));
        // The reset is pressed again once everything is back.
        steps.extend(resets.iter().map(|b| operate(ran_at + 1.6, b, true)));
        steps.extend(resets.iter().map(|b| operate(ran_at + 1.7, b, false)));
        steps.extend(running.iter().map(|m| stopped(ran_at + 3.0, m)));
        let failed = walk(steps);
        let never: std::collections::BTreeSet<&String> = failed
            .iter()
            .filter(|s| s.t < ran_at + 1.1)
            .map(|s| &s.note)
            .collect();
        let again: Vec<&str> = failed
            .iter()
            .filter(|s| s.t > ran_at + 1.1 && !never.contains(&s.note))
            .map(|s| s.note.as_str())
            .collect();
        (!again.is_empty()).then(|| {
            format!(
                "{} run again after the {of} is switched back on",
                again.join(" ")
            )
        })
    })
    .collect();
    failures
}
