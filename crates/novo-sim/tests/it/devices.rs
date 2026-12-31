use std::collections::{BTreeMap, BTreeSet};

use novo_core::{
    Document, Endpoint, Pin, Placement, Point, PotentialId, PotentialKind, SymbolId, SymbolRole, Tx,
};
use novo_sim::{Direction, MotorRun, PoleState, device_states, settle};

fn put(tx: &mut Tx<'_>, page: novo_core::PageId, key: &str, x: f64, pins: &[&str]) -> SymbolId {
    let pins = pins
        .iter()
        .enumerate()
        .map(|(i, n)| Pin::new(*n, i as f64 * 8.0, 0.0))
        .collect();
    tx.place_symbol(
        page,
        key,
        Placement::at(Point::new(x, 0.0)),
        pins,
        SymbolRole::Unassigned,
    )
    .unwrap()
}

fn feed(tx: &mut Tx<'_>, page: novo_core::PageId, x: f64, p: PotentialId) -> SymbolId {
    tx.place_symbol(
        page,
        "t/feed",
        Placement::at(Point::new(x, -20.0)),
        vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)],
        SymbolRole::PotentialFeed { potential: p },
    )
    .unwrap()
}

/// Wires `feeds[i]` to pin `i` of `load` and reports its state.
fn run(key: &str, pins: &[&str], feeds: &[(&str, PotentialKind)]) -> Doc {
    let mut doc = Document::default();
    let ((load, count), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let load = put(tx, page, key, 0.0, pins);
            for (i, (name, kind)) in feeds.iter().enumerate() {
                let p = tx.add_potential(*name, *kind)?;
                let f = feed(tx, page, i as f64 * 8.0, p);
                tx.connect(Endpoint::pin(f, 1), Endpoint::pin(load, i as u16))?;
            }
            Ok((load, feeds.len()))
        })
        .unwrap();
    let _ = count;
    Doc { doc, load }
}

struct Doc {
    doc: Document,
    load: SymbolId,
}

impl Doc {
    fn motor(&self) -> MotorRun {
        let project = self.doc.project();
        let netlist = project.netlist();
        let none = BTreeSet::new();
        let settled = settle(project, &netlist, &PoleState::all_open(), &none, &none);
        device_states(project, &netlist, &settled).motors[&self.load]
    }

    fn lamp(&self) -> bool {
        let project = self.doc.project();
        let netlist = project.netlist();
        let none = BTreeSet::new();
        let settled = settle(project, &netlist, &PoleState::all_open(), &none, &none);
        device_states(project, &netlist, &settled).lamps[&self.load]
    }
}

use PotentialKind::{DcNegative, DcPositive, Line, Neutral};
const U: &[&str] = &["U1", "V1", "W1", "PE"];

#[test]
fn a_lamp_lights_between_two_potentials() {
    let on = run(
        "iec/signalling/lamp",
        &["X1", "X2"],
        &[("L1", Line), ("N", Neutral)],
    );
    assert!(on.lamp());
    let same = run("iec/signalling/lamp", &["X1", "X2"], &[("L1", Line)]);
    assert!(!same.lamp());
}

#[test]
fn a_motor_turns_with_the_phase_sequence() {
    let fwd = run(
        "iec/motors/motor_3ph",
        U,
        &[("L1", Line), ("L2", Line), ("L3", Line)],
    );
    assert_eq!(
        fwd.motor(),
        MotorRun::Running {
            direction: Direction::Forward,
            speed: 0
        }
    );
    // Rotations of the sequence still run forward; swapping two reverses.
    let rot = run(
        "iec/motors/motor_3ph",
        U,
        &[("L2", Line), ("L3", Line), ("L1", Line)],
    );
    assert_eq!(
        rot.motor(),
        MotorRun::Running {
            direction: Direction::Forward,
            speed: 0
        }
    );
    let rev = run(
        "iec/motors/motor_3ph",
        U,
        &[("L1", Line), ("L3", Line), ("L2", Line)],
    );
    assert_eq!(
        rev.motor(),
        MotorRun::Running {
            direction: Direction::Reverse,
            speed: 0
        }
    );
}

#[test]
fn a_motor_on_two_phases_hums_and_on_none_stands() {
    let two = run("iec/motors/motor_3ph", U, &[("L1", Line), ("L2", Line)]);
    assert_eq!(two.motor(), MotorRun::PhaseLoss);
    let one = run("iec/motors/motor_3ph", U, &[("L1", Line)]);
    assert_eq!(one.motor(), MotorRun::Stopped);
    let none = run("iec/motors/motor_3ph", U, &[]);
    assert_eq!(none.motor(), MotorRun::Stopped);
}

#[test]
fn single_phase_and_dc_motors() {
    let ac = run(
        "iec/motors/motor_1ph",
        &["U1", "U2", "PE"],
        &[("L1", Line), ("N", Neutral)],
    );
    assert_eq!(
        ac.motor(),
        MotorRun::Running {
            direction: Direction::Forward,
            speed: 0
        }
    );
    let dc = run(
        "iec/motors/motor_dc",
        &["A1", "A2"],
        &[("P", DcPositive), ("M", DcNegative)],
    );
    assert!(matches!(
        dc.motor(),
        MotorRun::Running {
            direction: Direction::Forward,
            ..
        }
    ));
    let back = run(
        "iec/motors/motor_dc",
        &["A1", "A2"],
        &[("M", DcNegative), ("P", DcPositive)],
    );
    assert!(matches!(
        back.motor(),
        MotorRun::Running {
            direction: Direction::Reverse,
            ..
        }
    ));
}

#[test]
fn a_dahlander_runs_at_the_speed_of_the_fed_set() {
    let pins = ["1U", "1V", "1W", "2U", "2V", "2W", "PE"];
    let low = run(
        "iec/motors/motor_3ph_dahlander",
        &pins,
        &[("L1", Line), ("L2", Line), ("L3", Line)],
    );
    assert!(matches!(low.motor(), MotorRun::Running { speed: 0, .. }));
}

/// F8-2: a green lamp glowed amber, because only a `color` property was read.
#[test]
fn a_lamp_takes_its_colour_from_its_symbol() {
    let colour = |key: &str| {
        let lamp = run(key, &["X1", "X2"], &[("L1", Line), ("N", Neutral)]);
        let project = lamp.doc.project();
        novo_sim::lamp_color(project, project.symbol(lamp.load).unwrap())
    };
    assert_eq!(
        colour("iec/signalling/lamp_green").as_deref(),
        Some("green")
    );
    assert_eq!(colour("iec/signalling/lamp"), None);
}

/// Three phases into `key`'s pins `L1 L2 L3`, its `U V W` wired to a three-phase motor, with an
/// unpowered brake coil on the page when `brake` is set: (motor turns, motor waits, `key` is a
/// coil).
fn behind(key: &str, brake: bool) -> (bool, bool, bool) {
    let mut doc = Document::default();
    let ((unit, motor), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let unit = put(tx, page, key, 0.0, &["L1", "L2", "L3", "U", "V", "W"]);
            let motor = put(tx, page, "iec/motors/motor_3ph", 100.0, U);
            if brake {
                put(tx, page, "iec/coils/brake", 200.0, &["A1", "A2"]);
            }
            for (i, name) in ["L1", "L2", "L3"].iter().enumerate() {
                let p = tx.add_potential(*name, Line)?;
                let f = feed(tx, page, i as f64 * 8.0, p);
                tx.connect(Endpoint::pin(f, 1), Endpoint::pin(unit, i as u16))?;
                tx.connect(
                    Endpoint::pin(unit, 3 + i as u16),
                    Endpoint::pin(motor, i as u16),
                )?;
            }
            Ok((unit, motor))
        })
        .unwrap();
    let project = doc.project();
    let netlist = project.netlist();
    let none = BTreeSet::new();
    let settled = settle(project, &netlist, &PoleState::all_open(), &none, &none);
    let states = device_states(project, &netlist, &settled);
    (
        states.motors[&motor] != MotorRun::Stopped,
        states.waiting.contains(&motor),
        novo_sim::is_coil(project.symbol(unit).unwrap()),
    )
}

/// Whether the motor behind a brake-less `key` is reported as running on an assumed command.
fn assumed(key: &str) -> bool {
    let mut doc = Document::default();
    let (motor, _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let unit = put(tx, page, key, 0.0, &["L1", "L2", "L3", "U", "V", "W"]);
            let motor = put(tx, page, "iec/motors/motor_3ph", 100.0, U);
            for (i, name) in ["L1", "L2", "L3"].iter().enumerate() {
                let p = tx.add_potential(*name, Line)?;
                let f = feed(tx, page, i as f64 * 8.0, p);
                tx.connect(Endpoint::pin(f, 1), Endpoint::pin(unit, i as u16))?;
                tx.connect(
                    Endpoint::pin(unit, 3 + i as u16),
                    Endpoint::pin(motor, i as u16),
                )?;
            }
            Ok(motor)
        })
        .unwrap();
    let project = doc.project();
    let netlist = project.netlist();
    let none = BTreeSet::new();
    let settled = settle(project, &netlist, &PoleState::all_open(), &none, &none);
    device_states(project, &netlist, &settled)
        .assumed
        .contains(&motor)
}

#[test]
fn a_braked_motor_on_a_drive_stands_while_its_brake_is_shut() {
    let drive = "iec/drives/frequency_converter";
    let (runs, waits, _) = behind(drive, true);
    assert!(!runs && waits, "runs {runs}, waits {waits}");
    let (_, waits, _) = behind(drive, false);
    assert!(!waits, "a drive without a brake does not wait");
    assert!(assumed(drive), "its run command is assumed, and said to be");
}

#[test]
fn a_transformer_drawn_as_coils_never_pulls_in() {
    let (_, _, coil) = behind("iec/transformers/transformer_1ph_coil", false);
    assert!(!coil);
}

fn state_continues(tx: &mut Tx<'_>, name: PotentialId, earlier: PotentialId) {
    novo_sim::same::state(tx, name, Some(earlier)).unwrap();
}

/// What a motor on these supplies does when the second name is stated to continue the first.
fn motor_on_two_names(key: &str, pins: &[&str], feeds: &[(&str, PotentialKind)]) -> MotorRun {
    let mut drawn = run(key, pins, feeds);
    drawn
        .doc
        .transact("State", |tx| {
            let id = |name: &str| {
                tx.project()
                    .potentials()
                    .find(|p| p.name == name)
                    .unwrap()
                    .id
            };
            let (second, first) = (id("MB1"), id("MA1"));
            state_continues(tx, second, first);
            Ok(())
        })
        .unwrap();
    drawn.motor()
}

/// One conductor is one phase to the loads too, not only to the colour of the wire.
#[test]
fn two_names_of_one_conductor_feed_a_motor_as_one() {
    let one_phase = motor_on_two_names(
        "iec/motors/motor_1ph",
        &["U1", "U2", "PE"],
        &[("MA1", Line), ("MB1", Line)],
    );
    assert_eq!(one_phase, MotorRun::Stopped);
    let three = motor_on_two_names(
        "iec/motors/motor_3ph",
        U,
        &[("MA1", Line), ("MA2", Line), ("MB1", Line)],
    );
    assert_eq!(three, MotorRun::PhaseLoss);
}

/// PW-B-318. One drawing of the case table: what is named where, what is closed, and what one
/// node must then read. Nodes are letters; pins on the same node are wired together.
struct Case {
    what: &'static str,
    /// Name, kind, node, and what the project says it continues.
    names: &'static [(&'static str, PotentialKind, &'static str, &'static str)],
    /// Closed contacts between two nodes.
    closed: &'static [(&'static str, &'static str)],
    /// Distribution blocks.
    blocks: &'static [[&'static str; 3]],
    /// Transformers: primary, primary, secondary.
    transformers: &'static [[&'static str; 3]],
    probe: &'static str,
    /// The one name the node carries, or `None` for a short circuit.
    want: Option<&'static str>,
}

fn read_case(case: &Case) -> Vec<String> {
    let mut doc = Document::default();
    let mut made = (Vec::new(), BTreeMap::new());
    doc.transact("Draw", |tx| {
        let page = tx.add_page("1")?;
        let mut contacts = Vec::new();
        let mut nodes: BTreeMap<&str, Vec<Endpoint>> = BTreeMap::new();
        let mut x = 0.0;
        let mut at = || {
            x += 40.0;
            x
        };
        let mut ids = BTreeMap::new();
        for &(name, kind, node, _) in case.names {
            let p = tx.add_potential(name, kind)?;
            ids.insert(name, p);
            let f = feed(tx, page, at(), p);
            nodes.entry(node).or_default().push(Endpoint::pin(f, 1));
        }
        for &(name, _, _, continues) in case.names {
            if !continues.is_empty() {
                state_continues(tx, ids[name], ids[continues]);
            }
        }
        for &(a, b) in case.closed {
            let s = put(tx, page, "iec/contacts/no", at(), &["1", "2"]);
            tx.update::<novo_core::SymbolInstance>(s, |s| s.pass_through = vec![vec![0, 1]])?;
            nodes.entry(a).or_default().push(Endpoint::pin(s, 0));
            nodes.entry(b).or_default().push(Endpoint::pin(s, 1));
            contacts.push(s);
        }
        for block in case.blocks {
            let s = put(tx, page, "iec/modules/module_box_3", at(), &["1", "2", "3"]);
            tx.update::<novo_core::SymbolInstance>(s, |s| s.pass_through = vec![vec![0, 1, 2]])?;
            for (pin, &node) in block.iter().enumerate() {
                nodes
                    .entry(node)
                    .or_default()
                    .push(Endpoint::pin(s, pin as u16));
            }
            contacts.push(s);
        }
        for transformer in case.transformers {
            let s = tx.place_symbol(
                page,
                "iec/transformers/transformer_1ph",
                Placement::at(Point::new(at(), 80.0)),
                vec![
                    Pin::new("1.1", 0.0, 0.0),
                    Pin::new("1.2", 4.0, 0.0),
                    Pin::new("L+", 0.0, 8.0),
                    Pin::new("L-", 4.0, 8.0),
                ],
                SymbolRole::Unassigned,
            )?;
            for (pin, &node) in [0, 1, 2].into_iter().zip(transformer) {
                nodes.entry(node).or_default().push(Endpoint::pin(s, pin));
            }
        }
        for ends in nodes.values() {
            for pair in ends.windows(2) {
                tx.connect(pair[0], pair[1])?;
            }
        }
        made = (contacts, nodes);
        Ok(())
    })
    .unwrap();
    let (contacts, nodes) = made;
    let project = doc.project();
    let netlist = project.netlist();
    let none = BTreeSet::new();
    let mut poles = novo_sim::rest_state(project);
    for &s in &contacts {
        poles.set(s, 0, true);
    }
    let mut held = BTreeSet::new();
    let mut settled = settle(project, &netlist, &poles, &none, &held);
    for _ in 0..3 {
        held.clone_from(&settled.energized);
        settled = settle(project, &netlist, &poles, &none, &held);
    }
    let name = |p: &PotentialId| project.potential(*p).unwrap().name.clone();
    match settled.solution.of(&netlist, nodes[case.probe][0]) {
        novo_sim::Live::Carries(p) => vec![name(p)],
        novo_sim::Live::Shorted(p) => p.iter().map(name).collect(),
        novo_sim::Live::Dead => Vec::new(),
    }
}

/// Real short circuits stay red whatever the wires are called, and a rail that the project says
/// is a further name of another is one conductor.
#[test]
fn only_what_the_project_states_is_read_as_one_conductor() {
    use PotentialKind::{DcNegative, DcPositive, Neutral, Signal};
    const NONE: &[[&str; 3]] = &[];
    macro_rules! case {
        ($what:literal, $names:expr, $closed:expr, $blocks:expr, $tr:expr, $probe:literal, $want:expr) => {
            Case {
                what: $what,
                names: $names,
                closed: $closed,
                blocks: $blocks,
                transformers: $tr,
                probe: $probe,
                want: $want,
            }
        };
    }
    // Supply, contact, contact, supply.
    const TWO: &[(&str, &str)] = &[("a", "m"), ("m", "b")];
    const THREE: &[(&str, &str)] = &[("a", "m"), ("m", "n"), ("n", "b")];
    // A reversing starter behind breakers (L1 to x, L3 to y) on the motor wires U and W.
    const FORWARD: &[(&str, &str)] = &[("a", "x"), ("c", "y"), ("x", "u"), ("y", "w")];
    const REVERSE: &[(&str, &str)] = &[("a", "x"), ("c", "y"), ("x", "w"), ("y", "u")];
    const BOTH: &[(&str, &str)] = &[
        ("a", "x"),
        ("c", "y"),
        ("x", "u"),
        ("y", "w"),
        ("x", "w"),
        ("y", "u"),
    ];
    const UW: &[(&str, PotentialKind, &str, &str)] = &[
        ("L1", Line, "a", ""),
        ("L3", Line, "c", ""),
        ("U", Line, "u", "L1"),
        ("W", Line, "w", "L3"),
    ];
    // Main contactor, distribution block, two rails with their own names.
    const MAIN: &[(&str, &str)] = &[("a", "q")];
    const BLOCK: &[[&str; 3]] = &[["q", "b", "c"]];
    const BRIDGED: &[(&str, &str)] = &[("a", "q"), ("d", "q")];
    const PRIMARY: &[[&str; 3]] = &[["p", "n", "b"]];
    // A converter output, a wire behind it, the rail.
    const THREE_S: &[(&str, &str)] = &[("s", "m"), ("m", "b")];
    let cases = [
        case!(
            "L to N",
            &[("L", Line, "a", ""), ("N", Neutral, "b", "")],
            TWO,
            NONE,
            NONE,
            "m",
            None
        ),
        case!(
            "L1 to L2",
            &[("L1", Line, "a", ""), ("L2", Line, "b", "")],
            TWO,
            NONE,
            NONE,
            "m",
            None
        ),
        case!(
            "plus to minus",
            &[("+", DcPositive, "a", ""), ("-", DcNegative, "b", "")],
            TWO,
            NONE,
            NONE,
            "m",
            None
        ),
        case!(
            "1L1 to 2L1",
            &[("1L1", Line, "a", ""), ("2L1", Line, "b", "")],
            TWO,
            NONE,
            NONE,
            "m",
            None
        ),
        case!(
            "24 V to 0 V by way of a signal wire",
            &[
                ("24V", DcPositive, "a", ""),
                ("SIG", Signal, "m", ""),
                ("0V", DcNegative, "b", "")
            ],
            THREE,
            NONE,
            NONE,
            "n",
            None
        ),
        case!(
            "L1 to L2 by way of a wire U",
            &[
                ("L1", Line, "a", ""),
                ("U", Signal, "m", ""),
                ("L2", Line, "b", "")
            ],
            THREE,
            NONE,
            NONE,
            "n",
            None
        ),
        case!(
            "a signal output onto 0 V",
            &[("Q0", Signal, "a", ""), ("0V", DcNegative, "b", "")],
            TWO,
            NONE,
            NONE,
            "m",
            None
        ),
        case!(
            "230 V on a transformer's 24 V output",
            &[
                ("L1", Line, "a", ""),
                ("MAINS", Line, "p", ""),
                ("N", Neutral, "n", ""),
                ("24VAC", Line, "b", "")
            ],
            TWO,
            NONE,
            PRIMARY,
            "m",
            None
        ),
        case!(
            "230 V on a 24 V output said to continue it",
            &[
                ("L1", Line, "a", ""),
                ("MAINS", Line, "p", ""),
                ("N", Neutral, "n", ""),
                ("24VAC", Line, "b", "L1")
            ],
            TWO,
            NONE,
            PRIMARY,
            "m",
            None
        ),
        case!(
            "a rail behind a breaker said to continue the converter output",
            &[
                ("MAINS", Line, "p", ""),
                ("N", Neutral, "n", ""),
                ("T:L+", Line, "s", ""),
                ("CC", Line, "b", "T:L+")
            ],
            THREE_S,
            NONE,
            &[["p", "n", "s"]],
            "m",
            Some("T:L+")
        ),
        case!(
            "230 V onto a rail that continues a converter output",
            &[
                ("MAINS", Line, "p", ""),
                ("N", Neutral, "n", ""),
                ("L1", Line, "a", ""),
                ("T:L+", Line, "s", ""),
                ("CC", Line, "b", "T:L+")
            ],
            &[("s", "m"), ("m", "b"), ("a", "m")],
            NONE,
            &[["p", "n", "s"]],
            "m",
            None
        ),
        case!(
            "two converter outputs joined",
            &[
                ("MAINS", Line, "p", ""),
                ("N", Neutral, "n", ""),
                ("24A", Line, "a", ""),
                ("24B", Line, "b", "")
            ],
            TWO,
            NONE,
            &[["p", "n", "a"], ["p", "n", "b"]],
            "m",
            None
        ),
        case!(
            "L2 to a motor wire V1, unstated",
            &[("L2", Line, "a", ""), ("V1", Line, "b", "")],
            TWO,
            NONE,
            NONE,
            "m",
            None
        ),
        case!(
            "L2 to a motor wire V1, stated",
            &[("L2", Line, "a", ""), ("V1", Line, "b", "L2")],
            TWO,
            NONE,
            NONE,
            "m",
            Some("L2")
        ),
        case!(
            "reversing starter, forward",
            UW,
            FORWARD,
            NONE,
            NONE,
            "x",
            Some("L1")
        ),
        case!(
            "reversing starter, both contactors in, one side",
            UW,
            BOTH,
            NONE,
            NONE,
            "x",
            None
        ),
        case!(
            "reversing starter, both contactors in, other side",
            UW,
            BOTH,
            NONE,
            NONE,
            "y",
            None
        ),
        case!(
            "rails behind a block, stated",
            &[
                ("MA1", Line, "a", ""),
                ("MB1", Line, "b", "MA1"),
                ("MC1", Line, "c", "MA1")
            ],
            MAIN,
            BLOCK,
            NONE,
            "q",
            Some("MA1")
        ),
        case!(
            "two stated rails with the incoming name out of sight",
            &[
                ("MA1", Line, "x", ""),
                ("MB1", Line, "b", "MA1"),
                ("MC1", Line, "c", "MA1")
            ],
            &[],
            BLOCK,
            NONE,
            "b",
            Some("MA1")
        ),
        case!(
            "a rail stated through another",
            &[
                ("MA1", Line, "a", ""),
                ("MB1", Line, "b", "MA1"),
                ("MD1", Line, "c", "MB1")
            ],
            MAIN,
            BLOCK,
            NONE,
            "q",
            Some("MA1")
        ),
        case!(
            "rails behind a block, unstated",
            &[("MA1", Line, "a", ""), ("MB1", Line, "b", "")],
            MAIN,
            BLOCK,
            NONE,
            "q",
            None
        ),
        case!(
            "a second phase bridged onto stated rails",
            &[
                ("MA1", Line, "a", ""),
                ("MB1", Line, "b", "MA1"),
                ("MA2", Line, "d", "")
            ],
            BRIDGED,
            BLOCK,
            NONE,
            "q",
            None
        ),
        case!(
            "a rail stated for one phase, wired to another",
            &[
                ("MA2", Line, "a", ""),
                ("MB1", Line, "b", "MA1"),
                ("MA1", Line, "x", "")
            ],
            MAIN,
            BLOCK,
            NONE,
            "q",
            None
        ),
        case!(
            "a statement that runs into a circle",
            &[
                ("A", Line, "a", "B"),
                ("B", Line, "b", "C"),
                ("C", Line, "x", "B")
            ],
            TWO,
            NONE,
            NONE,
            "m",
            None
        ),
        case!(
            "a neutral said to continue a phase",
            &[("L", Line, "a", ""), ("N", Neutral, "b", "L")],
            TWO,
            NONE,
            NONE,
            "m",
            None
        ),
        case!(
            "minus said to continue plus",
            &[("+", DcPositive, "a", ""), ("-", DcNegative, "b", "+")],
            TWO,
            NONE,
            NONE,
            "m",
            None
        ),
        case!(
            "a phase said to continue a neutral by way of a signal name",
            &[
                ("N", Neutral, "a", ""),
                ("S", Signal, "x", "N"),
                ("L", Line, "b", "S")
            ],
            TWO,
            NONE,
            NONE,
            "m",
            None
        ),
        // A known limit, as before this rule: motor wires that swap phases when the starter
        // reverses must not be stated, and stated they show a short in reverse.
        case!(
            "reversing starter in reverse, motor wires stated",
            UW,
            REVERSE,
            NONE,
            NONE,
            "x",
            None
        ),
        case!(
            "names that continue each other",
            &[("A", Line, "a", "B"), ("B", Line, "b", "A")],
            TWO,
            NONE,
            NONE,
            "m",
            None
        ),
    ];
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|case| {
            let read = read_case(case);
            let right = match case.want {
                Some(name) => read == [name],
                None => read.len() > 1,
            };
            (!right).then(|| format!("{}: {read:?}", case.what))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// What the field must refuse is what the simulation would drop without a sign, and a statement
/// kept as text (an earlier test build) says nothing, which shows the short.
#[test]
fn a_statement_that_would_say_nothing_is_refused() {
    let mut doc = Document::default();
    let ((a, b, n), _) = doc
        .transact("Draw", |tx| {
            let a = tx.add_potential("MA1", Line)?;
            let b = tx.add_potential("MB1", Line)?;
            let n = tx.add_potential("N", Neutral)?;
            let page = tx.add_page("1")?;
            for (x, p) in [(0.0, a), (10.0, b), (20.0, n)] {
                feed(tx, page, x, p);
            }
            state_continues(tx, b, a);
            Ok((a, b, n))
        })
        .unwrap();
    let project = doc.project();
    assert!(novo_sim::can_continue(project, b, a).is_ok());
    assert!(novo_sim::can_continue(project, a, b).is_err(), "a circle");
    assert!(novo_sim::can_continue(project, a, a).is_err(), "itself");
    assert!(novo_sim::can_continue(project, n, a).is_err(), "a neutral");
    // Each link may be possible while the chain is not: a signal between a phase and a neutral.
    let (signal, _) = doc
        .transact("Chain", |tx| {
            let s = tx.add_potential("S", PotentialKind::Signal)?;
            let page = tx.add_page("2")?;
            feed(tx, page, 0.0, s);
            state_continues(tx, s, n);
            Ok(s)
        })
        .unwrap();
    assert!(
        novo_sim::can_continue(doc.project(), a, signal).is_err(),
        "a phase into N"
    );
    doc.transact("Other order", |tx| {
        novo_sim::same::state(tx, signal, None)?;
        state_continues(tx, a, signal);
        Ok(())
    })
    .unwrap();
    assert!(
        novo_sim::can_continue(doc.project(), signal, n).is_err(),
        "N under a signal that already has a phase behind it"
    );
    doc.transact("Text", |tx| {
        tx.update::<novo_core::Potential>(b, |p| {
            p.properties.insert(
                novo_sim::CONTINUES_KEY.to_owned(),
                novo_core::Value::Text("MA1".to_owned()),
            );
        })
    })
    .unwrap();
    let potential = doc.project().potential(b).unwrap();
    assert_eq!(novo_sim::stated_continues(potential), None);
}

/// A stated second name is still "the supply" when the live view says why a wire carries it.
#[test]
fn why_follows_a_stated_second_name_back_to_its_supply() {
    let mut doc = Document::default();
    let (contact, _) = doc
        .transact("Draw", |tx| {
            let earlier = tx.add_potential("L4", PotentialKind::Line)?;
            let second = tx.add_potential("L5", PotentialKind::Line)?;
            let page = tx.add_page("1")?;
            feed(tx, page, 0.0, earlier);
            let from = feed(tx, page, 40.0, second);
            let contact = put(tx, page, "iec/contacts/no", 80.0, &["1", "2"]);
            tx.update::<novo_core::SymbolInstance>(contact, |s| {
                s.pass_through = vec![vec![0, 1]];
            })?;
            tx.connect(Endpoint::pin(from, 1), Endpoint::pin(contact, 0))?;
            state_continues(tx, second, earlier);
            Ok(contact)
        })
        .unwrap();
    let project = doc.project();
    let netlist = project.netlist();
    let none = BTreeSet::new();
    let mut poles = novo_sim::rest_state(project);
    poles.set(contact, 0, true);
    let settled = settle(project, &netlist, &poles, &none, &none);
    let net = netlist.net_of(Endpoint::pin(contact, 1)).unwrap();
    let said = novo_sim::explain::explain_net(project, &netlist, &settled, net, None);
    assert!(
        matches!(said.verdict, novo_sim::explain::Verdict::Carries(_)),
        "{:?}",
        said.verdict
    );
}
