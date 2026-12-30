use std::collections::BTreeSet;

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

/// PW-B-318: a distribution block behind the main contactor hands one phase on to two rails with
/// names of their own. That is one conductor, not a short circuit; two phases there still are.
#[test]
fn a_supply_renamed_behind_a_block_does_not_short_against_itself() {
    let at_block = |bridged: bool| {
        let mut doc = Document::default();
        let mut made = (Vec::new(), Vec::new());
        doc.transact("Draw", |tx| {
            made = (Vec::new(), Vec::new());
            let page = tx.add_page("1")?;
            for (row, phase) in ["1", "2"].iter().enumerate() {
                let x = row as f64 * 100.0;
                let main = tx.add_potential(format!("MA{phase}"), Line)?;
                let f = feed(tx, page, x, main);
                let q = put(tx, page, "iec/contacts/no", x + 8.0, &["1", "2"]);
                let block = put(
                    tx,
                    page,
                    "iec/modules/module_box_3",
                    x + 16.0,
                    &["1", "2", "3"],
                );
                tx.update::<novo_core::SymbolInstance>(q, |s| s.pass_through = vec![vec![0, 1]])?;
                tx.update::<novo_core::SymbolInstance>(block, |s| {
                    s.pass_through = vec![vec![0, 1, 2]]
                })?;
                tx.connect(Endpoint::pin(f, 1), Endpoint::pin(q, 0))?;
                tx.connect(Endpoint::pin(q, 1), Endpoint::pin(block, 0))?;
                for (pin, rail) in [(1, "MB"), (2, "MC")] {
                    let p = tx.add_potential(format!("{rail}{phase}"), Line)?;
                    let r = feed(tx, page, x + 24.0 + f64::from(pin) * 8.0, p);
                    tx.connect(Endpoint::pin(block, pin as u16), Endpoint::pin(r, 1))?;
                }
                made.0.push(q);
                made.1.push(block);
            }
            Ok(())
        })
        .unwrap();
        if bridged {
            let ends = (Endpoint::pin(made.1[0], 0), Endpoint::pin(made.1[1], 0));
            doc.transact("Bridge", |tx| tx.connect(ends.0, ends.1))
                .unwrap();
        }
        let project = doc.project();
        let netlist = project.netlist();
        let none = BTreeSet::new();
        let mut poles = novo_sim::rest_state(project);
        for &q in &made.0 {
            poles.set(q, 0, true);
        }
        let settled = settle(project, &netlist, &poles, &none, &none);
        let live = settled.solution.of(&netlist, Endpoint::pin(made.1[0], 0));
        match live {
            novo_sim::Live::Carries(p) => vec![project.potential(*p).unwrap().name.clone()],
            novo_sim::Live::Shorted(p) => p
                .iter()
                .map(|p| project.potential(*p).unwrap().name.clone())
                .collect(),
            novo_sim::Live::Dead => Vec::new(),
        }
    };
    assert_eq!(at_block(false), ["MA1"]);
    assert_eq!(
        at_block(true),
        ["MA1", "MA2"],
        "a bridge between two phases is still a short"
    );
}

/// A reversing starter behind a breaker, its motor wires named: one contactor in is one phase on
/// each wire, both in is a dead short that the new names must not hide.
#[test]
fn a_reversing_starter_with_both_contactors_in_is_still_a_short() {
    let at_in = |k1: bool, k2: bool| {
        let mut doc = Document::default();
        let mut made = None;
        doc.transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let breaker: Vec<_> = (0..2)
                .map(|i| put(tx, page, "iec/contacts/no", i as f64 * 40.0, &["1", "2"]))
                .collect();
            let k: Vec<_> = (0..4)
                .map(|i| {
                    put(
                        tx,
                        page,
                        "iec/contacts/no",
                        100.0 + i as f64 * 40.0,
                        &["1", "2"],
                    )
                })
                .collect();
            for &s in breaker.iter().chain(&k) {
                tx.update::<novo_core::SymbolInstance>(s, |s| s.pass_through = vec![vec![0, 1]])?;
            }
            for (i, name) in ["L1", "L3"].iter().enumerate() {
                let p = tx.add_potential(*name, Line)?;
                let f = feed(tx, page, i as f64 * 8.0, p);
                tx.connect(Endpoint::pin(f, 1), Endpoint::pin(breaker[i], 0))?;
                // K1 takes L1 straight through, K2 crosses.
                tx.connect(Endpoint::pin(breaker[i], 1), Endpoint::pin(k[i], 0))?;
                tx.connect(Endpoint::pin(k[i], 0), Endpoint::pin(k[2 + i], 0))?;
            }
            for (i, name) in ["U", "W"].iter().enumerate() {
                let p = tx.add_potential(*name, Line)?;
                let f = feed(tx, page, 200.0 + i as f64 * 8.0, p);
                tx.connect(Endpoint::pin(k[i], 1), Endpoint::pin(f, 1))?;
                tx.connect(Endpoint::pin(k[2 + (1 - i)], 1), Endpoint::pin(f, 1))?;
            }
            made = Some((breaker, k));
            Ok(())
        })
        .unwrap();
        let (breaker, k) = made.unwrap();
        let project = doc.project();
        let netlist = project.netlist();
        let none = BTreeSet::new();
        let mut poles = PoleState::all_open();
        for &q in &breaker {
            poles.set(q, 0, true);
        }
        for (i, &s) in k.iter().enumerate() {
            poles.set(s, 0, if i < 2 { k1 } else { k2 });
        }
        let settled = settle(project, &netlist, &poles, &none, &none);
        let name = |p| project.potential(p).unwrap().name.clone();
        match settled.solution.of(&netlist, Endpoint::pin(k[0], 0)) {
            novo_sim::Live::Carries(p) => vec![name(*p)],
            novo_sim::Live::Shorted(p) => p.iter().map(|&p| name(p)).collect(),
            novo_sim::Live::Dead => Vec::new(),
        }
    };
    assert_eq!(at_in(true, false), ["L1"]);
    assert_eq!(at_in(false, true), ["L1"]);
    assert_eq!(at_in(true, true), ["L1", "L3"]);
}

/// PW-B-318: the converter's output wire has no name of its own, and a block behind it gives it
/// two. That is still one conductor.
#[test]
fn an_unnamed_converter_output_named_twice_behind_a_block_is_no_short() {
    let mut doc = Document::default();
    let (block, _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let l = tx.add_potential("L1", Line)?;
            let n = tx.add_potential("N", PotentialKind::Neutral)?;
            let transformer = tx.place_symbol(
                page,
                "iec/transformers/transformer_1ph",
                Placement::at(Point::new(0.0, 40.0)),
                vec![
                    Pin::new("1.1", 0.0, 0.0),
                    Pin::new("1.2", 4.0, 0.0),
                    Pin::new("L+", 0.0, 8.0),
                    Pin::new("L-", 4.0, 8.0),
                ],
                SymbolRole::Unassigned,
            )?;
            for (pin, p) in [(0u16, l), (1, n)] {
                let f = feed(tx, page, f64::from(pin) * 8.0, p);
                tx.connect(Endpoint::pin(f, 1), Endpoint::pin(transformer, pin))?;
            }
            let block = put(tx, page, "iec/modules/module_box_3", 40.0, &["1", "2", "3"]);
            tx.update::<novo_core::SymbolInstance>(block, |s| {
                s.pass_through = vec![vec![0, 1, 2]]
            })?;
            tx.connect(Endpoint::pin(transformer, 2), Endpoint::pin(block, 0))?;
            for (pin, name) in [(1u16, "24A"), (2, "24B")] {
                let p = tx.add_potential(name, PotentialKind::DcPositive)?;
                let r = feed(tx, page, 60.0 + f64::from(pin) * 8.0, p);
                tx.connect(Endpoint::pin(block, pin), Endpoint::pin(r, 1))?;
            }
            Ok(block)
        })
        .unwrap();
    let project = doc.project();
    let netlist = project.netlist();
    let none = BTreeSet::new();
    let poles = novo_sim::rest_state(project);
    // Twice: the outlets are fed once the converter's inputs are known to be live.
    let first = settle(project, &netlist, &poles, &none, &none);
    let settled = settle(project, &netlist, &poles, &none, &first.energized);
    let live = settled.solution.of(&netlist, Endpoint::pin(block, 0));
    assert!(
        matches!(live, novo_sim::Live::Carries(_)),
        "one conductor, got {live:?}"
    );
}

/// PW-B-318, from review: two supplies joined through two closed contacts are a short circuit,
/// with nothing between them but the wire.
#[test]
fn two_supplies_through_two_closed_contacts_stay_a_short() {
    use PotentialKind::{DcNegative, DcPositive, Neutral};
    for (a, b) in [
        (("L", Line), ("N", Neutral)),
        (("L1", Line), ("L2", Line)),
        (("+", DcPositive), ("-", DcNegative)),
    ] {
        let mut doc = Document::default();
        let mut made = Vec::new();
        doc.transact("Draw", |tx| {
            made.clear();
            let page = tx.add_page("1")?;
            for x in [20.0, 60.0] {
                let s = put(tx, page, "iec/contacts/no", x, &["1", "2"]);
                tx.update::<novo_core::SymbolInstance>(s, |s| s.pass_through = vec![vec![0, 1]])?;
                made.push(s);
            }
            for (x, (name, kind), end) in [
                (0.0, a, Endpoint::pin(made[0], 0)),
                (100.0, b, Endpoint::pin(made[1], 1)),
            ] {
                let p = tx.add_potential(name, kind)?;
                let f = feed(tx, page, x, p);
                tx.connect(Endpoint::pin(f, 1), end)?;
            }
            tx.connect(Endpoint::pin(made[0], 1), Endpoint::pin(made[1], 0))?;
            Ok(())
        })
        .unwrap();
        let project = doc.project();
        let netlist = project.netlist();
        let none = BTreeSet::new();
        let mut poles = PoleState::all_open();
        for &s in &made {
            poles.set(s, 0, true);
        }
        let first = settle(project, &netlist, &poles, &none, &none);
        let settled = settle(project, &netlist, &poles, &none, &first.energized);
        let live = settled.solution.of(&netlist, Endpoint::pin(made[1], 0));
        assert!(
            matches!(live, novo_sim::Live::Shorted(_)),
            "{} against {}: {live:?}",
            a.0,
            b.0
        );
    }
}
