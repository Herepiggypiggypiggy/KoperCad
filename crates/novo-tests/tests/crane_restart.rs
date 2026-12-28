//! No generated crane starts again by itself. For a single hoist crane, a double girder crane
//! and a tandem crane: every motion is commanded, then stopped by the emergency stop, a motor
//! breaker trip, a motor temperature trip or the loss of the supply. After the cause is put
//! back (and the reset pressed) nothing may move until the button is let go and pressed again.

use std::collections::BTreeSet;

use novo_addons::kit_content::crane_answers::crane_answers;
use novo_addons::kit_content::generators::GENERATORS;
use novo_addons::kit_content::wizard::{NoPicks, Wizard};
use novo_core::{Document, Endpoint, Project, SymbolRole};
use novo_examples::crane_profile::run::run;
use novo_sim::inject::Defect;
use novo_sim::walkthrough::{Action, Check, MotorIs, NetIs, Verdict, Walkthrough, run as walk};
use serde_json::{Value, json};

#[path = "support/crane_kit.rs"]
mod crane_kit;
use crane_kit::{Kit, read};

/// The tandem interface unit is a black box to the simulation. Its permission outputs are taken
/// as closed, the worst case for a restart: wires across each input and output pair.
fn permission_given(drawing: &str, wiring: &str) -> String {
    let drawing: toml::Table = drawing.parse().expect("drawing");
    let wiring: toml::Table = wiring.parse().expect("wiring");
    let lines: BTreeSet<&str> = drawing["element"]
        .as_array()
        .expect("elements")
        .iter()
        .filter(|e| e.get("kind").and_then(|k| k.as_str()) == Some("interruption"))
        .filter(|e| e["name"].as_str().is_some_and(|n| n.ends_with("_S0")))
        .filter_map(|e| e["id"].as_str())
        .collect();
    let mut out = String::new();
    for w in wiring["wire"].as_array().expect("wires") {
        let (from, to) = (
            w["from"].as_str().unwrap_or(""),
            w["to"].as_str().unwrap_or(""),
        );
        let Some((point, _)) = from.split_once(':') else {
            continue;
        };
        if let Some((unit, pin)) = to.split_once(':')
            && lines.contains(point)
            && unit.contains("_UO")
            && let Ok(n) = pin.parse::<u32>()
        {
            let page = w["page"].as_str().expect("page");
            out.push_str(&format!(
                "\n[[wire]]\npage = \"{page}\"\nfrom = \"{unit}:{n}\"\nto = \"{unit}:{}\"\n",
                n + 1
            ));
        }
    }
    // The E-stop contacts of a radio receiver: released, so closed. Only with a receiver: on a
    // pendant crane these points stand either side of the real E-stop button.
    if !drawing["element"].to_string().contains("_UR\"") {
        return out;
    }
    let mut points: std::collections::BTreeMap<(&str, &str), &str> = Default::default();
    for e in drawing["element"].as_array().expect("elements") {
        if e.get("kind").and_then(|k| k.as_str()) == Some("interruption")
            && let (Some(page), Some(name), Some(id)) =
                (e["page"].as_str(), e["name"].as_str(), e["id"].as_str())
        {
            points.insert((page, name), id);
        }
    }
    for ((page, name), from) in &points {
        let Some(stem) = name.strip_suffix("_FROM_SAFETY") else {
            continue;
        };
        let back = format!("{stem}_TO_SAFETY");
        if let Some(to) = points.get(&(*page, back.as_str())) {
            out.push_str(&format!(
                "\n[[wire]]\npage = \"{page}\"\nfrom = \"{from}:#0\"\nto = \"{to}:#0\"\n"
            ));
        }
    }
    out
}

/// A radio receiver's outputs are drawn as sources of the control voltage, so the simulation
/// would have every command on. Released is the state this test starts from.
fn outputs_released(wiring: &str) -> String {
    wiring
        .split("[[wire]]")
        .map(|block| {
            if !block.contains("_UR:") {
                return block.to_owned();
            }
            block
                .lines()
                .filter(|l| !l.starts_with("potential = "))
                .map(|l| format!("{l}\n"))
                .collect()
        })
        .collect::<Vec<_>>()
        .join("[[wire]]")
}

/// The generated projects of one crane: kind of the wizard and the motors per travel axis.
fn crane(kind: &str, travel_motors: u64) -> Vec<(String, Document)> {
    crane_with(kind, travel_motors, &[])
}

fn crane_with(
    kind: &str,
    travel_motors: u64,
    answers: &[(&str, Value)],
) -> Vec<(String, Document)> {
    let kit = Kit::load();
    let wizard = Wizard::parse(&read("wizards/configure-crane-std.wizard.toml"), GENERATORS)
        .expect("the wizard");
    let mut a = wizard.defaults(GENERATORS);
    a.insert("crane_kind".into(), json!(kind));
    for (m, fast, slow) in [
        ("bridge", 12.0, 4.0),
        ("crab", 6.0, 2.0),
        ("hoist", 20.0, 6.0),
    ] {
        a.insert(format!("motors_{m}_current_fast_a"), json!(fast));
        a.insert(format!("motors_{m}_current_slow_a"), json!(slow));
    }
    a.insert("motors_bridge_count".into(), json!(travel_motors));
    a.insert("motors_crab_count".into(), json!(travel_motors));
    for (key, value) in answers {
        a.insert((*key).into(), value.clone());
    }
    wizard.reconcile(&mut a, GENERATORS, &NoPicks);
    let params = wizard.params(&a, GENERATORS).expect("parameters");
    let made = run(&kit.files(), &kit.library, &crane_answers(&params)).expect("generates");
    made.projects
        .iter()
        .map(|p| {
            let mut doc = Document::new(Project::new(""));
            let mut texts = p.texts.clone();
            texts.wiring = outputs_released(&texts.wiring);
            texts
                .wiring
                .push_str(&permission_given(&texts.drawing, &texts.wiring));
            let spec = texts.parse().expect("spec");
            novo_examples::build::build_spec(&mut doc, &spec).expect("builds");
            (p.name.clone(), doc)
        })
        .collect()
}

/// The devices of the project that have a symbol of this kind, by tag.
fn devices(project: &Project, kind: &str) -> Vec<String> {
    let mut out = BTreeSet::new();
    for symbol in project.symbols() {
        if symbol.symbol.0.rsplit('/').next() == Some(kind)
            && let Some(device) = symbol.device().and_then(|d| project.device(d))
        {
            out.insert(device.tag.to_string());
        }
    }
    out.into_iter().collect()
}

struct Plant<'a> {
    project: &'a Project,
    /// Motion buttons of the pendant.
    buttons: Vec<String>,
    estops: Vec<String>,
    reset: Vec<String>,
    breakers: Vec<String>,
    thermal: Vec<String>,
    contactors: Vec<String>,
}

impl<'a> Plant<'a> {
    fn of(project: &'a Project) -> Self {
        let mut reset = devices(project, "pushbutton_no");
        reset.sort();
        Self {
            project,
            buttons: devices(project, "pushbutton_2step"),
            // One per pendant. A radio crane has its E-stop on the transmitter: none here.
            estops: devices(project, "emergency_stop_2ch"),
            reset,
            breakers: devices(project, "motor_protection_breaker"),
            thermal: devices(project, "ptc_relay"),
            contactors: devices(project, "main_3p"),
        }
    }

    /// Walks the steps and gives the motion contactors that are pulled in at the end.
    fn pulled_in(&self, steps: &[Action]) -> BTreeSet<String> {
        self.watch(&[steps.to_vec()]).remove(0)
    }

    /// Walks the parts one after another in one run and gives, after each part, the motion
    /// contactors that are pulled in. One run costs far less than replaying each part from the
    /// start: a step of the two-crane drawing takes about 0.2 s to solve.
    fn watch(&self, parts: &[Vec<Action>]) -> Vec<BTreeSet<String>> {
        let mut w = Walkthrough::new("restart");
        let mut t = 1.0;
        let mut asked_at = Vec::new();
        let mut length = 0;
        for part in parts {
            for step in part {
                w = w.at(t, step.clone());
                t += 1.0;
                length += 1;
            }
            t += 1.0;
            asked_at.push(length);
            for device in &self.contactors {
                let check = Check::Coil {
                    device: device.clone(),
                    on: true,
                };
                w = w.at(t, Action::Expect { check });
                length += 1;
            }
            t += 1.0;
        }
        let report = walk(self.project, &w);
        asked_at
            .into_iter()
            .map(|first| {
                let asked = &report.steps[first..first + self.contactors.len()];
                let held: BTreeSet<&String> = self
                    .contactors
                    .iter()
                    .zip(asked)
                    .filter(|(_, step)| step.verdict == Verdict::Pass)
                    .map(|(device, _)| device)
                    .collect();
                // A motor only gets power through its crane's main contactor: a direction
                // contactor that is in while the main contactor is out moves nothing.
                held.iter()
                    .filter(|d| {
                        held.iter()
                            .any(|m| m.starts_with("=WCTL") && crane_of(m) == crane_of(d))
                    })
                    .map(|d| (*d).clone())
                    .collect()
            })
            .collect()
    }

    /// Switch on: every panel button pressed once (the reset), then once more (Control on).
    fn switch_on(&self) -> Vec<Action> {
        let once = || self.reset.iter().flat_map(|b| [hold(b), release(b)]);
        once().chain(once()).collect()
    }
}

/// The crane part of a tag's location (`+A1`).
fn crane_of(tag: &str) -> &str {
    tag.find("+A").map_or("", |i| &tag[i..i + 3])
}

fn hold(device: &str) -> Action {
    Action::Operate {
        device: device.into(),
        pin: None,
        operated: true,
    }
}

fn release(device: &str) -> Action {
    Action::Operate {
        device: device.into(),
        pin: None,
        operated: false,
    }
}

/// A way the crane is stopped and how it is put back.
struct Cause {
    name: String,
    /// The tripping device, for a cause that belongs to one drive.
    drive: Option<String>,
    /// The crane an emergency stop belongs to.
    crane: Option<String>,
    stop: Vec<Action>,
    back: Vec<Action>,
}

fn causes(plant: &Plant) -> Vec<Cause> {
    let mut out: Vec<Cause> = plant
        .estops
        .iter()
        .map(|estop| Cause {
            name: format!("emergency stop {estop}"),
            drive: None,
            crane: Some(crane_of(estop).into()),
            stop: vec![hold(estop)],
            back: vec![release(estop)],
        })
        .collect();
    assert!(!out.is_empty(), "an emergency stop button");
    // The simulation feeds named potentials by themselves, so the supply is taken away at the
    // potentials: the incoming phases and the control voltage.
    // A tandem names them per crane (`C2.MA1`).
    let lost: Vec<Defect> = plant
        .project
        .potentials()
        .map(|p| p.name.to_string())
        .filter(|name| {
            let base = name.rsplit('.').next().expect("a name");
            ["MA1", "MA2", "MA3", "CC", "CE"].contains(&base)
        })
        .map(|potential| Defect::PhaseLost { potential })
        .collect();
    assert!(lost.len() >= 5, "the supply's potentials");
    out.push(Cause {
        name: "loss of the supply".into(),
        drive: None,
        crane: None,
        stop: lost
            .iter()
            .map(|d| Action::Inject { with: d.clone() })
            .collect(),
        back: lost
            .iter()
            .map(|d| Action::Repair { with: d.clone() })
            .collect(),
    });
    for device in &plant.breakers {
        let with = Defect::Tripped {
            device: device.clone(),
        };
        out.push(Cause {
            name: format!("breaker trip {device}"),
            drive: Some(device.clone()),
            crane: None,
            stop: vec![Action::Inject { with: with.clone() }],
            back: vec![Action::Repair { with }],
        });
    }
    // A temperature relay trips by dropping out, which moves all its contacts.
    for device in &plant.thermal {
        let with = Defect::CoilOpen {
            device: device.clone(),
        };
        out.push(Cause {
            name: format!("motor temperature trip {device}"),
            drive: Some(device.clone()),
            crane: None,
            stop: vec![Action::Inject { with: with.clone() }],
            back: vec![Action::Repair { with }],
        });
    }
    out
}

fn check(kind: &str, travel_motors: u64) {
    for (name, doc) in crane(kind, travel_motors) {
        let plant = Plant::of(doc.project());
        assert!(plant.buttons.len() >= 4, "{name}: hoist and travel buttons");
        let at_rest = plant.pulled_in(&plant.switch_on());
        let causes = causes(&plant);
        // One thread per button; the results are read in the order of the buttons.
        let found: Vec<(Vec<String>, BTreeSet<String>)> = std::thread::scope(|scope| {
            let (plant, name, at_rest, causes) = (&plant, &name, &at_rest, &causes);
            let runs: Vec<_> = plant
                .buttons
                .iter()
                .map(|button| {
                    scope.spawn(move || check_button(plant, name, button, at_rest, causes))
                })
                .collect();
            runs.into_iter()
                .map(|r| r.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
                .collect()
        });
        for cause in causes.iter() {
            assert!(
                found.iter().any(|f| f.1.contains(&cause.name)),
                "{name}: {} never tried",
                cause.name
            );
        }
        let faults: Vec<String> = found.into_iter().flat_map(|f| f.0).collect();
        assert!(
            faults.is_empty(),
            "{} faults:\n{}",
            faults.len(),
            faults.join("\n")
        );
    }
}

/// One held motion button against the emergency stop, the loss of the supply and every trip of
/// its own drive. Gives the faults and the causes that were tried.
fn check_button(
    plant: &Plant,
    name: &str,
    button: &str,
    at_rest: &BTreeSet<String>,
    causes: &[Cause],
) -> (Vec<String>, BTreeSet<String>) {
    let mine: Vec<&Cause> = causes
        .iter()
        .filter(|cause| cause.crane.as_deref().is_none_or(|c| c == crane_of(button)))
        .collect();
    let mut run = plant.switch_on();
    run.push(hold(button));
    let moving: BTreeSet<String> = plant.pulled_in(&run).difference(at_rest).cloned().collect();
    // Each crane of a tandem has its own pendant, which drives that crane only.
    let other: Vec<&String> = moving
        .iter()
        .filter(|d| crane_of(d) != crane_of(button))
        .collect();
    assert!(other.is_empty(), "{name}: {button} also moves {other:?}");
    assert!(!moving.is_empty(), "{name}: {button} moves nothing");
    // A trip is only tried on a button of its own drive: the function and location of a device.
    let mine: Vec<&Cause> = mine
        .into_iter()
        .filter(|cause| {
            cause.drive.as_ref().is_none_or(|device| {
                let drive = &device[..=device.rfind('-').expect("a device tag")];
                moving.iter().any(|m| m.starts_with(drive))
            })
        })
        .collect();
    // One walk per button. Each cause is held all the way through: stopped, put back, reset
    // pressed. Then the button is let go, the control switched on and the button pressed again,
    // which must move and is where the next cause starts.
    let mut parts = vec![run];
    for cause in &mine {
        let mut anew = vec![release(button)];
        anew.extend(plant.switch_on());
        anew.push(hold(button));
        parts.extend([
            cause.stop.clone(),
            cause.back.clone(),
            plant.switch_on(),
            anew,
        ]);
    }
    let seen = plant.watch(&parts);
    let mut faults = Vec::new();
    let mut tried = BTreeSet::new();
    for (cause, after) in mine.iter().zip(seen[1..].as_chunks::<4>().0) {
        let [stopped, back, reset, by_hand] = after;
        tried.insert(cause.name.clone());
        let still: Vec<&String> = moving.intersection(stopped).collect();
        // A trip only has to stop its own drive.
        if cause.drive.is_none() && !still.is_empty() {
            faults.push(format!(
                "{name}: {button}: {} does not stop {still:?}",
                cause.name
            ));
        }
        if !moving.is_subset(by_hand) {
            faults.push(format!(
                "{name}: {button}: {} leaves the crane unable to move",
                cause.name
            ));
        }
        for (when, now) in [("put back", back), ("reset", reset)] {
            let again: Vec<&String> = moving
                .intersection(now)
                .filter(|d| !stopped.contains(*d) && !d.starts_with("=WCTL"))
                .collect();
            if !again.is_empty() {
                faults.push(format!(
                    "{name}: {button} held: {} {when}, {again:?} starts again",
                    cause.name
                ));
            }
        }
    }
    (faults, tried)
}

#[test]
fn a_single_hoist_crane_does_not_start_again_by_itself() {
    check("single", 1);
}

#[test]
fn a_double_girder_crane_does_not_start_again_by_itself() {
    check("single", 2);
}

#[test]
fn a_slewing_crane_does_not_start_again_by_itself() {
    check("slewing", 1);
}

#[test]
fn a_tandem_crane_does_not_start_again_by_itself() {
    check("tandem", 1);
}

/// The supply goes and comes back.
fn supply_loss(plant: &Plant) -> Cause {
    causes(plant)
        .into_iter()
        .find(|c| c.name == "loss of the supply")
        .expect("the loss of supply")
}

/// A panel button that sticks while the supply is away, with a motion button held.
#[test]
fn a_stuck_panel_button_and_a_held_motion_button_start_nothing() {
    let mut faults = Vec::new();
    for (name, doc) in crane("single", 1) {
        let plant = Plant::of(doc.project());
        let at_rest = plant.pulled_in(&plant.switch_on());
        let loss = supply_loss(&plant);
        for stuck in &plant.reset {
            for button in &plant.buttons {
                let mut steps = plant.switch_on();
                steps.push(hold(button));
                steps.extend(loss.stop.clone());
                steps.push(hold(stuck));
                steps.extend(loss.back.clone());
                // The other panel buttons are pressed as usual.
                for other in plant.reset.iter().filter(|b| *b != stuck) {
                    steps.extend([hold(other), release(other), hold(other), release(other)]);
                }
                let back = plant.pulled_in(&steps);
                // The operator lets go of the motion button and presses it again.
                steps.extend([release(button), hold(button)]);
                for (when, now) in [("held", back), ("pressed again", plant.pulled_in(&steps))] {
                    let moving: Vec<&String> = now.difference(&at_rest).collect();
                    if !moving.is_empty() {
                        faults.push(format!(
                            "{name}: {stuck} stuck, {button} {when}: {moving:?}"
                        ));
                    }
                }
            }
        }
    }
    assert!(
        faults.is_empty(),
        "{} faults:\n{}",
        faults.len(),
        faults.join("\n")
    );
}

/// With remote reset, one signal from the radio resets the emergency stop and a second, new one
/// switches the control on.
#[test]
fn one_remote_reset_signal_does_not_switch_the_control_on() {
    for (name, doc) in crane_with(
        "single",
        1,
        &[
            ("controller_kind", json!("radio")),
            ("radio_profile", json!("radio_10")),
        ],
    ) {
        let project = doc.project();
        let plant = Plant::of(project);
        let signal = Defect::ShortTo {
            at: format!("{}:A1", remote_reset_relay(project)),
            potential: "CC".into(),
        };
        let press = [
            Action::Inject {
                with: signal.clone(),
            },
            Action::Repair { with: signal },
        ];
        let main_in = |steps: &[Action]| {
            plant
                .pulled_in(steps)
                .iter()
                .any(|d| d.starts_with("=WCTL"))
        };
        // After power-up nothing is reset yet: the same start as after an emergency stop.
        // The receiver's command lines are names, which the simulation feeds by themselves:
        // released, they carry nothing.
        let mut steps: Vec<Action> = project
            .potentials()
            .filter(|p| p.name.starts_with("SIG_"))
            .map(|p| Action::Inject {
                with: Defect::PhaseLost {
                    potential: p.name.clone(),
                },
            })
            .collect();
        steps.extend(press.clone());
        assert!(
            !main_in(&steps),
            "{name}: one signal switched the control on"
        );
        steps.extend(press);
        assert!(
            main_in(&steps),
            "{name}: the second signal did not switch on"
        );
    }
}

/// The relay that the radio's reset signal picks up: the relay coil
/// whose A1 is wired to the `RESET_REQ` point.
fn remote_reset_relay(project: &Project) -> String {
    let netlist = project.netlist();
    for symbol in project.symbols() {
        let SymbolRole::Interruption { name } = &symbol.role else {
            continue;
        };
        if !name.ends_with("RESET_REQ") {
            continue;
        }
        let Some(net) = netlist.net_of(Endpoint::pin(symbol.id, 0)) else {
            continue;
        };
        for other in project.symbols() {
            if other.symbol.0.ends_with("/coils/relay")
                && netlist.net_of(Endpoint::pin(other.id, 0)) == Some(net)
                && let Some(device) = other.device().and_then(|d| project.device(d))
            {
                return device.tag.to_string();
            }
        }
    }
    panic!("no relay on RESET_REQ");
}

/// The default crane as it ships in the kit.
fn default_crane() -> (String, Document) {
    let kit = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/crane-kit/pack/data/examples/default-crane");
    let read = |_: &str, path: &str| {
        std::fs::read_to_string(kit.join(path.trim_start_matches("default-crane/")))
            .map_err(|e| e.to_string())
    };
    let example =
        novo_examples::external::load_one("crane-kit", "default-crane/example.toml", &read)
            .unwrap_or_else(|e| panic!("default crane: {e:?}"));
    let mut doc = Document::new(Project::new(""));
    novo_examples::build::build_spec(&mut doc, &example.spec).expect("builds");
    ("default crane".into(), doc)
}

/// The failed expectations of one walk.
fn failures(project: &Project, steps: &[Action]) -> Vec<String> {
    let mut w = Walkthrough::new("live");
    // The operator's steps a second apart; what is then expected is read at one moment, so
    // a long list of expectations does not run the plant on between them.
    let mut t = 1.0;
    for step in steps {
        if !matches!(step, Action::Expect { .. }) {
            t += 1.0;
        }
        w = w.at(t, step.clone());
    }
    walk(project, &w)
        .steps
        .iter()
        .filter(|s| s.verdict == Verdict::Fail)
        .map(|s| format!("{s:?}"))
        .collect()
}

/// One `tag:pin` on every net whose name starts with one of these.
fn points_named(project: &Project, prefixes: &[&str]) -> Vec<String> {
    project
        .netlist()
        .nets()
        .iter()
        .filter(|net| {
            net.defined.iter().any(|&p| {
                project.potential(p).is_some_and(|p| {
                    // With several cranes each has its own supply names, `C1.MB1`.
                    let base = p.name.rsplit('.').next().expect("a name");
                    prefixes.iter().any(|x| base.starts_with(x))
                })
            })
        })
        .filter_map(|net| {
            net.endpoints.iter().find_map(|end| {
                let Endpoint::Pin { symbol, pin } = *end else {
                    return None;
                };
                let symbol = project.symbol(symbol)?;
                let device = project.device(symbol.device()?)?;
                let pin = &symbol.pins.get(usize::from(pin))?.name;
                Some(format!("{}:{pin}", device.tag))
            })
        })
        .collect()
}

/// The live view as a user sees it: motors stand still at rest, a held pendant button runs one,
/// letting go stops it, and with the main switch off nothing runs and MB and MC are dead. One
/// test per crane, so they run side by side.
fn motors_follow_the_pendant(cranes: Vec<(String, Document)>) {
    let mut faults = Vec::new();
    for (name, doc) in &cranes {
        let project = doc.project();
        let plant = Plant::of(project);
        let motors: BTreeSet<String> = project
            .symbols()
            .filter(|s| novo_sim::is_motor(s))
            .filter_map(|s| Some(project.device(s.device()?)?.tag.to_string()))
            .collect();
        let switches = devices(project, "main_switch_3p")
            .into_iter()
            .chain(devices(project, "main_switch_4p"))
            .collect::<Vec<_>>();
        let points = points_named(project, &["MB", "MC"]);
        assert!(
            !motors.is_empty() && !switches.is_empty() && !plant.buttons.is_empty(),
            "{name}: motors, main switch and pendant"
        );
        assert!(!points.is_empty(), "{name}: the drawing names MB and MC");
        let stopped = || {
            motors.iter().map(|m| Action::Expect {
                check: Check::Motor {
                    device: m.clone(),
                    is: MotorIs::Stopped,
                },
            })
        };
        let mains = |is: NetIs| {
            points.iter().map(move |at| Action::Expect {
                check: Check::Net {
                    at: at.clone(),
                    is: is.clone(),
                },
            })
        };
        let mut rest = plant.switch_on();
        rest.extend(stopped());
        rest.extend(mains(NetIs::Live));
        let mut off = plant.switch_on();
        off.extend(switches.iter().map(|s| hold(s)));
        off.extend(mains(NetIs::Dead));
        off.extend(plant.buttons.iter().map(|b| hold(b)));
        off.extend(stopped());
        for (what, steps) in [("at rest", rest), ("main switch off", off)] {
            faults.extend(
                failures(project, &steps)
                    .into_iter()
                    .map(|f| format!("{name}, {what}: {f}")),
            );
        }
        // The main switch opened under a held button: every motor stops and no motor lead,
        // drive output or mains name stays live.
        let leads = points_named(project, &["M_", "MB", "MC"]);
        // One thread per button: each walk solves the whole crane many times over.
        let found: Vec<Vec<String>> = std::thread::scope(|scope| {
            let runs: Vec<_> = plant
                .buttons
                .iter()
                .map(|button| {
                    let (name, plant, motors, switches, leads, stopped) =
                        (name, &plant, &motors, &switches, &leads, &stopped);
                    scope.spawn(move || {
                        let mut faults = Vec::new();
                        // Some motor of this crane turns: the check for "all stopped" must fail.
                        let mine: Vec<&String> = motors
                            .iter()
                            .filter(|m| crane_of(m) == crane_of(button))
                            .collect();
                        let mut steps = plant.switch_on();
                        steps.push(hold(button));
                        steps.extend(mine.iter().map(|m| Action::Expect {
                            check: Check::Motor {
                                device: (*m).clone(),
                                is: MotorIs::Stopped,
                            },
                        }));
                        // Known gap (PW-B-166): on the safety PLC crane the hoist is released by relays the
                        // safety PLC drives, and the simulation has no model of that PLC. The hoist buttons
                        // therefore run nothing; this fails as soon as they do.
                        let no_plc_model = name.starts_with("safety_plc")
                            && (button.ends_with("S10c") || button.ends_with("S10d"));
                        if failures(project, &steps).is_empty() != no_plc_model {
                            faults.push(format!(
                                "{name}: {button} held, expected a running motor: {}",
                                !no_plc_model
                            ));
                        }
                        steps.truncate(plant.switch_on().len() + 1);
                        steps.push(release(button));
                        steps.extend(stopped());
                        faults.extend(
                            failures(project, &steps)
                                .into_iter()
                                .map(|f| format!("{name}, {button} let go: {f}")),
                        );
                        let mut steps = plant.switch_on();
                        steps.push(hold(button));
                        steps.extend(switches.iter().map(|s| hold(s)));
                        steps.extend(stopped());
                        steps.extend(leads.iter().map(|at| Action::Expect {
                            check: Check::Net {
                                at: at.clone(),
                                is: NetIs::Dead,
                            },
                        }));
                        faults.extend(failures(project, &steps).into_iter().map(|f| {
                            format!("{name}, main switch opened with {button} held: {f}")
                        }));
                        faults
                    })
                })
                .collect();
            runs.into_iter()
                .map(|r| r.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
                .collect()
        });
        faults.extend(found.into_iter().flatten());
        eprintln!(
            "checked {name}: {} motors, {} buttons",
            motors.len(),
            plant.buttons.len()
        );
    }
    assert!(
        faults.is_empty(),
        "{} faults:\n{}",
        faults.len(),
        faults.join("\n")
    );
}

fn kind_named(kind: &str) -> Vec<(String, Document)> {
    crane(kind, 2)
        .into_iter()
        .map(|(name, doc)| (format!("{kind} {name}"), doc))
        .collect()
}

#[test]
fn the_default_crane_runs_only_on_the_pendant() {
    motors_follow_the_pendant(vec![default_crane()]);
}

#[test]
fn a_single_hoist_crane_runs_only_on_the_pendant() {
    motors_follow_the_pendant(kind_named("single"));
}

#[test]
fn a_double_girder_crane_runs_only_on_the_pendant() {
    motors_follow_the_pendant(kind_named("two_cranes"));
}

#[test]
fn a_tandem_crane_runs_only_on_the_pendant() {
    motors_follow_the_pendant(kind_named("tandem"));
}

#[test]
fn a_slewing_crane_runs_only_on_the_pendant() {
    motors_follow_the_pendant(kind_named("slewing"));
}

#[test]
fn a_safety_plc_crane_runs_only_on_the_pendant() {
    motors_follow_the_pendant(kind_named("safety_plc"));
}

/// The brakes behind a rectifier are not cut off for good: a held pendant button gives each of
/// the default crane's its DC (PW-B-169).
#[test]
fn a_held_pendant_button_feeds_the_brakes_behind_the_rectifiers() {
    let (name, doc) = default_crane();
    let project = doc.project();
    let plant = Plant::of(project);
    let brakes: Vec<String> = devices(project, "brake")
        .into_iter()
        .filter(|d| d.ends_with('i'))
        .collect();
    assert_eq!(brakes.len(), 3, "{name}: {brakes:?}");
    let mut fed = BTreeSet::new();
    for button in &plant.buttons {
        let mut steps = plant.switch_on();
        steps.push(hold(button));
        for brake in &brakes {
            let check = Check::Coil {
                device: brake.clone(),
                on: true,
            };
            let mut walk = steps.clone();
            walk.push(Action::Expect { check });
            if failures(project, &walk).is_empty() {
                fed.insert(brake.clone());
            }
        }
    }
    assert_eq!(fed, brakes.iter().cloned().collect(), "{name}");
}

/// Each of the default crane's motors turns one way on one pendant button and the other way on
/// its partner (PW-B-182: the motor-side names M_HST01_U1, V1, W1 state no phase).
#[test]
fn the_default_cranes_motors_turn_both_ways() {
    let (name, doc) = default_crane();
    let project = doc.project();
    let plant = Plant::of(project);
    let motors: BTreeSet<String> = project
        .symbols()
        .filter(|s| novo_sim::is_motor(s))
        .filter_map(|s| Some(project.device(s.device()?)?.tag.to_string()))
        .collect();
    let mut turned = BTreeSet::new();
    for button in &plant.buttons {
        for motor in &motors {
            for is in [MotorIs::Forward, MotorIs::Reverse] {
                let mut steps = plant.switch_on();
                steps.push(hold(button));
                steps.push(Action::Expect {
                    check: Check::Motor {
                        device: motor.clone(),
                        is,
                    },
                });
                if failures(project, &steps).is_empty() {
                    turned.insert((motor.clone(), matches!(is, MotorIs::Forward)));
                }
            }
        }
    }
    let both: BTreeSet<(String, bool)> = motors
        .iter()
        .flat_map(|m| [(m.clone(), true), (m.clone(), false)])
        .collect();
    assert_eq!(turned, both, "{name}");
}
