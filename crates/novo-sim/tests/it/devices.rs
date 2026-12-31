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

/// A powered drive `-U1` with a motor, its run input named `U1:<input>` on a wire that does or
/// does not reach 24 V through a contact: does the drive have its run command?
fn commanded(input: &str, closed: bool) -> bool {
    commanded_from(input, closed, "+24V", DcPositive)
}

/// The same with the command contact fed from the supply `name`.
fn commanded_from(input: &str, closed: bool, name: &str, kind: PotentialKind) -> bool {
    let mut doc = Document::default();
    let ((motor, contact), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let device = tx.add_device(novo_core::DeviceTag::product("U1"), "")?;
            let pins = ["L1", "L2", "L3", "U", "V", "W"]
                .iter()
                .enumerate()
                .map(|(i, n)| Pin::new(*n, i as f64 * 8.0, 0.0))
                .collect();
            let drive = tx.place_symbol(
                page,
                "iec/drives/frequency_converter",
                Placement::at(Point::new(0.0, 0.0)),
                pins,
                SymbolRole::Device { device, main: true },
            )?;
            let motor = put(tx, page, "iec/motors/motor_3ph", 100.0, U);
            for (i, name) in ["L1", "L2", "L3"].iter().enumerate() {
                let p = tx.add_potential(*name, Line)?;
                let f = feed(tx, page, i as f64 * 8.0, p);
                tx.connect(Endpoint::pin(f, 1), Endpoint::pin(drive, i as u16))?;
                tx.connect(
                    Endpoint::pin(drive, 3 + i as u16),
                    Endpoint::pin(motor, i as u16),
                )?;
            }
            let signal = tx.add_potential(format!("U1:{input}"), PotentialKind::Signal)?;
            let run = feed(tx, page, 40.0, signal);
            let p = tx.add_potential(name, kind)?;
            let supply = feed(tx, page, 48.0, p);
            let contact = put(tx, page, "iec/contacts/no", 60.0, &["13", "14"]);
            tx.update::<novo_core::SymbolInstance>(contact, |s| s.pass_through = vec![vec![0, 1]])?;
            tx.connect(Endpoint::pin(supply, 0), Endpoint::pin(contact, 0))?;
            tx.connect(Endpoint::pin(contact, 1), Endpoint::pin(run, 0))?;
            Ok((motor, contact))
        })
        .unwrap();
    let project = doc.project();
    let netlist = project.netlist();
    let none = BTreeSet::new();
    let mut poles = PoleState::all_open();
    poles.set(contact, 0, closed);
    let settled = settle(project, &netlist, &poles, &none, &none);
    !device_states(project, &netlist, &settled)
        .idle
        .contains(&motor)
}

#[test]
fn a_drive_with_direction_inputs_waits_for_one_of_them() {
    for input in ["DI1", "FWD", "REV"] {
        assert!(!commanded(input, false), "{input} open");
        assert!(commanded(input, true), "{input} closed");
    }
}

/// Two drives on one command: the contact feeds `U1:FWD`, and the second drive shows that signal
/// at its own terminal labelled `U2.FWD`. Do the motors of the first and the second have the command?
fn commanded_together(closed: bool) -> [bool; 2] {
    commanded_on(["-U1", "-U2"], "-X1", "U2.FWD", closed).0
}

/// [`commanded_together`] with the drives, the strip and the terminal's label given; also
/// whether the drawing is called unclear for the first drive.
fn commanded_on(tags: [&str; 2], strip: &str, label: &str, closed: bool) -> ([bool; 2], bool) {
    let mut doc = Document::default();
    let ((motors, contact), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let mut phases = Vec::new();
            for name in ["L1", "L2", "L3"] {
                phases.push(tx.add_potential(name, Line)?);
            }
            let mut motors = Vec::new();
            for (n, tag) in tags.iter().enumerate() {
                let x = n as f64 * 200.0;
                let device = tx.add_device(novo_core::DeviceTag::parse(tag).expect("a tag"), "")?;
                let pins = ["L1", "L2", "L3", "U", "V", "W"]
                    .iter()
                    .enumerate()
                    .map(|(i, n)| Pin::new(*n, i as f64 * 8.0, 0.0))
                    .collect();
                let drive = tx.place_symbol(
                    page,
                    "iec/drives/frequency_converter",
                    Placement::at(Point::new(x, 0.0)),
                    pins,
                    SymbolRole::Device { device, main: true },
                )?;
                let motor = put(tx, page, "iec/motors/motor_3ph", x + 100.0, U);
                for (i, &p) in phases.iter().enumerate() {
                    let f = feed(tx, page, x + i as f64 * 8.0, p);
                    tx.connect(Endpoint::pin(f, 1), Endpoint::pin(drive, i as u16))?;
                    tx.connect(
                        Endpoint::pin(drive, 3 + i as u16),
                        Endpoint::pin(motor, i as u16),
                    )?;
                }
                motors.push(motor);
            }
            let signal = tx.add_potential("U1:FWD", PotentialKind::Signal)?;
            let p = tx.add_potential("+24V", DcPositive)?;
            let supply = feed(tx, page, 48.0, p);
            let contact = put(tx, page, "iec/contacts/no", 60.0, &["13", "14"]);
            tx.update::<novo_core::SymbolInstance>(contact, |s| s.pass_through = vec![vec![0, 1]])?;
            let run = feed(tx, page, 40.0, signal);
            tx.connect(Endpoint::pin(supply, 0), Endpoint::pin(contact, 0))?;
            tx.connect(Endpoint::pin(contact, 1), Endpoint::pin(run, 0))?;
            let strip = tx.add_terminal_strip(novo_core::DeviceTag::parse(strip)?)?;
            let terminal = tx.add_terminal(strip, label)?;
            let block = tx.place_symbol(
                page,
                "iec/terminals/terminal",
                Placement::at(Point::new(260.0, 40.0)),
                vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)],
                SymbolRole::Terminal {
                    terminals: vec![terminal],
                },
            )?;
            let shown = feed(tx, page, 260.0, signal);
            tx.connect(Endpoint::pin(shown, 0), Endpoint::pin(block, 0))?;
            Ok(([motors[0], motors[1]], contact))
        })
        .unwrap();
    let project = doc.project();
    let netlist = project.netlist();
    let none = BTreeSet::new();
    let mut poles = PoleState::all_open();
    poles.set(contact, 0, closed);
    let settled = settle(project, &netlist, &poles, &none, &none);
    let states = device_states(project, &netlist, &settled);
    (
        motors.map(|m| !states.idle.contains(&m)),
        states.unclear.contains(&motors[0]),
    )
}

#[test]
fn a_labelled_terminal_never_leaves_a_shared_tag_drive_running_by_itself() {
    let drives = ["=A+K1-U1", "=B+K2-U1"];
    for open in [false, true] {
        // Its own function and location, and its location alone: it waits for the contact.
        for strip in ["=A+K1-X1", "=T+K1-X1", "=A+F1-X1", "=T+F1-X1"] {
            let (runs, unclear) = commanded_on(drives, strip, "U1.FWD", open);
            if strip.ends_with("+K1-X1") {
                assert_eq!((runs[0], unclear), (open, false), "{strip} {open}");
            } else {
                assert_eq!((runs, unclear), ([false, false], true), "{strip} {open}");
            }
        }
        // Both drives in one cabinet: the location says neither.
        let (runs, unclear) = commanded_on(["=A+K1-U1", "=B+K1-U1"], "=T+K1-X1", "U1.FWD", open);
        assert_eq!((runs, unclear), ([false, false], true));
    }
}

#[test]
fn a_second_drive_on_the_same_command_waits_and_runs_with_the_first() {
    assert_eq!(commanded_together(false), [false, false], "contact open");
    assert_eq!(commanded_together(true), [true, true], "contact closed");
}

#[test]
fn a_drives_own_24_volts_named_as_a_signal_commands_it() {
    assert!(commanded_from("FWD", true, "24V.U1", PotentialKind::Signal));
    assert!(!commanded_from(
        "FWD",
        false,
        "24V.U1",
        PotentialKind::Signal
    ));
    // A status that only starts with 24V is no supply.
    assert!(!commanded_from(
        "FWD",
        true,
        "24V_OK",
        PotentialKind::Signal
    ));
}

/// A powered drive `=A-U1` with its motor and `U1:FWD` drawn. The command comes from a contact on
/// +24V, or from a PLC output. `other` places a second device `=B-U1`: a drive or a plain relay.
/// Returns whether the first motor has its command and whether the drawing is called unclear.
fn one_u1(other: Option<&str>, plc: bool, on: bool) -> (bool, bool) {
    let mut doc = Document::default();
    let ((motor, source), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let pins = |names: &[&str]| -> Vec<Pin> {
                names
                    .iter()
                    .enumerate()
                    .map(|(i, n)| Pin::new(*n, i as f64 * 8.0, 0.0))
                    .collect()
            };
            let device = tx.add_device(novo_core::DeviceTag::parse("=A-U1").expect("a tag"), "")?;
            let drive = tx.place_symbol(
                page,
                "iec/drives/frequency_converter",
                Placement::at(Point::new(0.0, 0.0)),
                pins(&["L1", "L2", "L3", "U", "V", "W"]),
                SymbolRole::Device { device, main: true },
            )?;
            if let Some(key) = other {
                let device =
                    tx.add_device(novo_core::DeviceTag::parse("=B-U1").expect("a tag"), "")?;
                tx.place_symbol(
                    page,
                    key,
                    Placement::at(Point::new(300.0, 0.0)),
                    pins(&["L1", "L2", "L3", "U", "V", "W"]),
                    SymbolRole::Device { device, main: true },
                )?;
            }
            let motor = put(tx, page, "iec/motors/motor_3ph", 100.0, U);
            for (i, name) in ["L1", "L2", "L3"].iter().enumerate() {
                let p = tx.add_potential(*name, Line)?;
                let f = feed(tx, page, i as f64 * 8.0, p);
                tx.connect(Endpoint::pin(f, 1), Endpoint::pin(drive, i as u16))?;
                tx.connect(
                    Endpoint::pin(drive, 3 + i as u16),
                    Endpoint::pin(motor, i as u16),
                )?;
            }
            let signal = tx.add_potential("U1:FWD", PotentialKind::Signal)?;
            let run = feed(tx, page, 40.0, signal);
            let p = tx.add_potential("+24V", DcPositive)?;
            let supply = feed(tx, page, 48.0, p);
            let source = if plc {
                let device = tx.add_device(novo_core::DeviceTag::product("A1"), "")?;
                let output = tx.place_symbol(
                    page,
                    "iec/plc/digital_output",
                    Placement::at(Point::new(60.0, 0.0)),
                    pins(&["Q0.0"]),
                    SymbolRole::Device {
                        device,
                        main: false,
                    },
                )?;
                tx.connect(Endpoint::pin(output, 0), Endpoint::pin(run, 0))?;
                output
            } else {
                let contact = put(tx, page, "iec/contacts/no", 60.0, &["13", "14"]);
                tx.update::<novo_core::SymbolInstance>(contact, |s| {
                    s.pass_through = vec![vec![0, 1]];
                })?;
                tx.connect(Endpoint::pin(supply, 0), Endpoint::pin(contact, 0))?;
                tx.connect(Endpoint::pin(contact, 1), Endpoint::pin(run, 0))?;
                contact
            };
            Ok((motor, source))
        })
        .unwrap();
    let project = doc.project();
    let netlist = project.netlist();
    let none = BTreeSet::new();
    let mut poles = PoleState::all_open();
    let mut forced = BTreeSet::new();
    if plc && on {
        forced.insert(source);
    } else if !plc {
        poles.set(source, 0, on);
    }
    let settled = settle(project, &netlist, &poles, &forced, &none);
    let states = device_states(project, &netlist, &settled);
    (
        !states.idle.contains(&motor),
        states.unclear.contains(&motor),
    )
}

#[test]
fn a_second_u1_that_is_no_drive_changes_nothing() {
    let other = Some("iec/contacts/no");
    assert_eq!(one_u1(other, false, false), (false, false));
    assert_eq!(one_u1(other, false, true), (true, false));
}

#[test]
fn a_plain_name_shared_by_two_drives_moves_neither() {
    let other = Some("iec/drives/frequency_converter");
    assert_eq!(one_u1(other, false, true), (false, true));
}

#[test]
fn a_plc_output_that_is_on_commands_the_drive() {
    assert_eq!(one_u1(None, true, false), (false, false));
    assert_eq!(one_u1(None, true, true), (true, false));
}
