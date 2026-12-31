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

/// A lamp on the supply `name` (and 0V), beside one drive per entry of `phases`, each with its
/// mains behind three switches that are closed as the entry says. Every drive states `stated`
/// as its own supply. Whether the lamp is lit.
fn own_supply_lamp(
    drive_symbol: &str,
    stated: Option<&str>,
    name: &str,
    kind: PotentialKind,
    phases: &[[bool; 3]],
) -> bool {
    own_supply_lamp_and_meter(drive_symbol, stated, name, kind, phases).0
}

/// The lamp of [`own_supply_lamp`] and what the multimeter reads on its positive pin.
fn own_supply_lamp_and_meter(
    drive_symbol: &str,
    stated: Option<&str>,
    name: &str,
    kind: PotentialKind,
    phases: &[[bool; 3]],
) -> (bool, f64) {
    let mut doc = Document::default();
    let mut switches = Vec::new();
    let lamp = doc
        .transact("Draw", |tx| {
            switches.clear();
            let page = tx.add_page("1")?;
            let mut mains = Vec::new();
            for l in ["L1", "L2", "L3"] {
                mains.push(tx.add_potential(l, Line)?);
            }
            for n in 0..phases.len() {
                let tag = novo_core::DeviceTag::product(format!("U{n}"));
                let device = tx.add_device(tag, "")?;
                if let Some(stated) = stated {
                    tx.update::<novo_core::Device>(device, |d| {
                        d.properties.insert(
                            novo_sim::OWN_SUPPLY_KEY.to_owned(),
                            novo_core::Value::Text(stated.to_owned()),
                        );
                    })?;
                }
                let pins = ["L1", "L2", "L3", "U", "V", "W"]
                    .iter()
                    .enumerate()
                    .map(|(i, n)| Pin::new(*n, i as f64 * 8.0, 0.0))
                    .collect();
                let x = 400.0 * n as f64;
                let drive = tx.place_symbol(
                    page,
                    drive_symbol,
                    Placement::at(Point::new(x, 0.0)),
                    pins,
                    SymbolRole::Device { device, main: true },
                )?;
                for (i, p) in mains.iter().enumerate() {
                    let f = feed(tx, page, x + i as f64 * 8.0, *p);
                    let q = put(
                        tx,
                        page,
                        "iec/contacts/no",
                        x + 200.0 + i as f64 * 8.0,
                        &["1", "2"],
                    );
                    tx.update::<novo_core::SymbolInstance>(q, |s| {
                        s.pass_through = vec![vec![0, 1]]
                    })?;
                    tx.connect(Endpoint::pin(f, 1), Endpoint::pin(q, 0))?;
                    tx.connect(Endpoint::pin(q, 1), Endpoint::pin(drive, i as u16))?;
                    switches.push(q);
                }
            }
            let lamp = put(tx, page, "iec/signalling/lamp", 100.0, &["X1", "X2"]);
            for (i, (name, kind)) in [(name, kind), ("0V", DcNegative)].iter().enumerate() {
                let p = tx.add_potential(*name, *kind)?;
                if i == 0 {
                    tx.update::<novo_core::Potential>(p, |p| p.voltage = Some(24.0))?;
                }
                let f = feed(tx, page, 40.0 + i as f64 * 8.0, p);
                tx.connect(Endpoint::pin(f, 1), Endpoint::pin(lamp, i as u16))?;
            }
            Ok(lamp)
        })
        .unwrap()
        .0;
    let project = doc.project();
    let netlist = project.netlist();
    let none = BTreeSet::new();
    let mut poles = PoleState::all_open();
    for (q, closed) in switches.iter().zip(phases.iter().flatten()) {
        poles.set(*q, 0, *closed);
    }
    let settled = settle(project, &netlist, &poles, &none, &none);
    let meter = novo_sim::network::analyse(project, &netlist, &poles);
    let pin = netlist.net_of(Endpoint::pin(lamp, 0)).unwrap();
    (
        device_states(project, &netlist, &settled).lamps[&lamp],
        meter.nets[pin.0 as usize].magnitude(),
    )
}

const DRIVE: &str = "iec/drives/frequency_converter";
const ON: [bool; 3] = [true; 3];
const OFF: [bool; 3] = [false; 3];

#[test]
fn a_drives_own_24v_dies_with_the_drive() {
    let lit = |stated, phases| own_supply_lamp(DRIVE, stated, "24V.B", DcPositive, &[phases]);
    let both = Some("24V.A, 24V.B");
    assert!(lit(both, ON), "lit while the drive has mains");
    assert!(!lit(both, OFF), "dark once the mains are gone");
    assert!(
        !lit(both, [true, true, false]),
        "dark with a phase missing: two of three are not enough"
    );
    assert!(
        lit(None, OFF),
        "a supply that no drive states as its own is left alone"
    );
}

#[test]
fn the_multimeter_reads_nothing_where_the_drives_own_24v_is_gone() {
    let both = |phases| own_supply_lamp_and_meter(DRIVE, Some("24V"), "24V", DcPositive, &[phases]);
    let (lit, volts) = both(ON);
    assert!(lit && volts > 20.0, "{lit} {volts}");
    let (lit, volts) = both(OFF);
    assert!(!lit && volts < 1.0, "{lit} {volts}");
}

#[test]
fn a_stated_supply_is_followed_whatever_kind_its_potential_has() {
    // A potential the user names `24V.U21` is a signal to the app, not a positive DC supply.
    let kind = novo_core::PotentialKind::Signal;
    let lit = |phases| own_supply_lamp(DRIVE, Some("24V.U21"), "24V.U21", kind, &[phases]);
    assert!(lit(ON));
    assert!(!lit(OFF));
}

#[test]
fn a_supply_two_drives_state_stays_while_one_has_mains() {
    let lit = |phases: &[[bool; 3]]| own_supply_lamp(DRIVE, Some("24V"), "24V", DcPositive, phases);
    assert!(lit(&[ON, OFF]));
    assert!(lit(&[OFF, ON]));
    assert!(!lit(&[OFF, OFF]));
}

#[test]
fn the_drive_box_of_the_crane_configurator_takes_its_24v_with_it() {
    let lit = |phases| {
        own_supply_lamp(
            "iec/modules/drive_vfd_brake",
            Some("DRIVE_24V"),
            "DRIVE_24V",
            novo_core::PotentialKind::Signal,
            &[phases],
        )
    };
    assert!(lit(ON));
    assert!(!lit(OFF));
    for missing in 0..3 {
        let mut phases = ON;
        phases[missing] = false;
        assert!(!lit(phases), "dark without phase {}", missing + 1);
    }
}

#[test]
fn a_statement_that_cannot_be_followed_is_reported() {
    use novo_sim::OwnSupplyProblem::{NotADrive, UnknownName};
    let problems = |symbol: &str, stated: &str| {
        let mut doc = Document::default();
        doc.transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let device = tx.add_device(novo_core::DeviceTag::product("U1"), "")?;
            tx.update::<novo_core::Device>(device, |d| {
                d.properties.insert(
                    novo_sim::OWN_SUPPLY_KEY.to_owned(),
                    novo_core::Value::Text(stated.to_owned()),
                );
            })?;
            let pins = vec![Pin::new("L1", 0.0, 0.0)];
            let drive = tx.place_symbol(
                page,
                symbol,
                Placement::at(Point::new(0.0, 0.0)),
                pins,
                SymbolRole::Device { device, main: true },
            )?;
            let l1 = tx.add_potential("L1", Line)?;
            let f = feed(tx, page, 0.0, l1);
            tx.connect(Endpoint::pin(f, 1), Endpoint::pin(drive, 0))?;
            let dc = tx.add_potential("24V", DcPositive)?;
            feed(tx, page, 40.0, dc);
            // A name left behind by a rename: the potential is there, nothing draws it.
            tx.add_potential("24V.old", DcPositive)?;
            tx.add_potential("N", novo_core::PotentialKind::Neutral)?;
            Ok(())
        })
        .unwrap();
        novo_sim::own_supply_problems(doc.project())
            .into_iter()
            .map(|(_, p)| p)
            .collect::<Vec<_>>()
    };
    assert_eq!(problems(DRIVE, "24V"), []);
    assert_eq!(
        problems(DRIVE, "24V, 24V.X, 24V.old, N"),
        [
            UnknownName("24V.X".to_owned()),
            UnknownName("24V.old".to_owned()),
            UnknownName("N".to_owned())
        ]
    );
    assert_eq!(problems("iec/signalling/lamp", "24V"), [NotADrive]);
}

#[test]
fn a_power_supply_that_is_on_keeps_a_supply_the_drive_also_states() {
    // Drive U1 states 24V and has no mains; transformer T1 makes 24V too.
    let lit = |transformer_fed: bool| {
        let mut doc = Document::default();
        let lamp = doc
            .transact("Draw", |tx| {
                let page = tx.add_page("1")?;
                let device = tx.add_device(novo_core::DeviceTag::product("U1"), "")?;
                tx.update::<novo_core::Device>(device, |d| {
                    d.properties.insert(
                        novo_sim::OWN_SUPPLY_KEY.to_owned(),
                        novo_core::Value::Text("24V".to_owned()),
                    );
                })?;
                let drive = tx.place_symbol(
                    page,
                    DRIVE,
                    Placement::at(Point::new(0.0, 0.0)),
                    vec![Pin::new("L1", 0.0, 0.0)],
                    SymbolRole::Device { device, main: true },
                )?;
                // The drive's mains pin leads to a wire that nothing feeds.
                let spare = put(tx, page, "iec/contacts/no", 80.0, &["1", "2"]);
                tx.connect(Endpoint::pin(spare, 1), Endpoint::pin(drive, 0))?;
                let t1 = put(
                    tx,
                    page,
                    "iec/transformers/transformer_1ph",
                    200.0,
                    &["1.1", "1.2", "L+", "L-"],
                );
                if transformer_fed {
                    for (pin, name, kind) in
                        [(0, "L1", Line), (1, "N", novo_core::PotentialKind::Neutral)]
                    {
                        let p = tx.add_potential(name, kind)?;
                        let f = feed(tx, page, 160.0 + pin as f64 * 8.0, p);
                        tx.connect(Endpoint::pin(f, 1), Endpoint::pin(t1, pin))?;
                    }
                } else {
                    let open = put(tx, page, "iec/contacts/no", 160.0, &["1", "2"]);
                    tx.connect(Endpoint::pin(open, 1), Endpoint::pin(t1, 0))?;
                }
                let lamp = put(tx, page, "iec/signalling/lamp", 100.0, &["X1", "X2"]);
                let v24 = tx.add_potential("24V", DcPositive)?;
                tx.set_pin_feed(t1, 2, Some(v24))?;
                tx.connect(Endpoint::pin(t1, 2), Endpoint::pin(lamp, 0))?;
                let zero = tx.add_potential("0V", DcNegative)?;
                let f = feed(tx, page, 48.0, zero);
                tx.connect(Endpoint::pin(f, 1), Endpoint::pin(lamp, 1))?;
                Ok(lamp)
            })
            .unwrap()
            .0;
        let project = doc.project();
        let netlist = project.netlist();
        let none = BTreeSet::new();
        let settled = settle(project, &netlist, &PoleState::all_open(), &none, &none);
        device_states(project, &netlist, &settled).lamps[&lamp]
    };
    assert!(lit(true), "the transformer's own output");
    assert!(!lit(false), "gone with both");
}
