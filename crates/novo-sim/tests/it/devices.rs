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

#[test]
fn a_soft_starter_is_powered_by_two_phases_and_ramps_to_mains() {
    use novo_sim::softstart::{SoftStart, powered};
    let pins = ["1L1", "3L2", "5L3"];
    let on = |feeds: &[(&str, PotentialKind)]| {
        let doc = run("iec/drives/soft_starter", &pins, feeds);
        let project = doc.doc.project();
        let netlist = project.netlist();
        let none = BTreeSet::new();
        let settled = settle(project, &netlist, &PoleState::all_open(), &none, &none);
        powered(project, &netlist, &settled) == [doc.load]
    };
    assert!(on(&[("L1", Line), ("L2", Line), ("L3", Line)]));
    assert!(!on(&[("L1", Line)]));

    let s = SoftStart {
        ramp_s: 4.0,
        start: 0.5,
    };
    assert_eq!(s.voltage(0.0), 0.5);
    assert_eq!(s.voltage(2.0), 0.75);
    assert_eq!(s.voltage(9.0), 1.0);
}

#[test]
fn a_dc_supply_says_what_its_loads_take() {
    let one = loads_of_dc_supplies(1);
    assert!(one[0].current.is_some_and(|i| i > 0.0), "{one:?}");
    // Two on one rail share it.
    let two = loads_of_dc_supplies(2);
    assert_eq!(two[0].current, one[0].current.map(|i| i / 2.0));
    assert_eq!(two[1].current, two[0].current);
}

/// Two supplies on one rail, the mains of the second switched off: the first carries it all,
/// and the second says nothing although its `L+` is live from beside it.
#[test]
fn a_supply_without_mains_takes_no_share() {
    let mut doc = Document::default();
    let ((on, off), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            const PINS: &[&str] = &["L", "N", "PE", "L+", "L-"];
            let on = put(tx, page, "iec/supplies/power_supply_dc", 0.0, PINS);
            let off = put(tx, page, "iec/supplies/power_supply_dc", 120.0, PINS);
            let lamp = put(tx, page, "iec/signalling/lamp", 240.0, &["X1", "X2"]);
            let line = tx.add_potential("L1", Line)?;
            let line = feed(tx, page, 300.0, line);
            let n = tx.add_potential("N", PotentialKind::Neutral)?;
            let n = feed(tx, page, 308.0, n);
            let open = put(tx, page, "iec/contacts/no", 320.0, &["13", "14"]);
            tx.update::<novo_core::SymbolInstance>(open, |s| s.pass_through = vec![vec![0, 1]])?;
            tx.connect(Endpoint::pin(line, 1), Endpoint::pin(on, 0))?;
            tx.connect(Endpoint::pin(line, 1), Endpoint::pin(open, 0))?;
            tx.connect(Endpoint::pin(open, 1), Endpoint::pin(off, 0))?;
            for psu in [on, off] {
                tx.connect(Endpoint::pin(n, 1), Endpoint::pin(psu, 1))?;
            }
            for (i, (name, kind, volts)) in [("+24V", DcPositive, 24.0), ("0V", DcNegative, 0.0)]
                .into_iter()
                .enumerate()
            {
                let (p, _) = tx.ensure_potential(novo_core::PotentialSpec {
                    name: name.into(),
                    kind,
                    voltage: Some(volts),
                })?;
                let rail = feed(tx, page, 340.0 + i as f64 * 8.0, p);
                for psu in [on, off] {
                    tx.connect(Endpoint::pin(rail, 1), Endpoint::pin(psu, 3 + i as u16))?;
                }
                tx.connect(Endpoint::pin(rail, 1), Endpoint::pin(lamp, i as u16))?;
            }
            Ok((on, off))
        })
        .unwrap();
    let project = doc.project();
    let netlist = project.netlist();
    let none = BTreeSet::new();
    let poles = PoleState::all_open();
    let settled = settle(project, &netlist, &poles, &none, &none);
    let analysis = novo_sim::network::analyse(project, &netlist, &poles);
    let loads = novo_sim::psu::loading(project, &netlist, &settled, &analysis);
    let of = |s| {
        loads
            .iter()
            .find(|l| l.symbol == s)
            .copied()
            .expect("listed")
    };
    assert!(of(on).powered && !of(off).powered, "{loads:?}");
    let rail = project
        .potentials()
        .find(|p| p.name == "+24V")
        .expect("the rail")
        .id;
    let whole = analysis.supplies.iter().find(|f| f.potential == rail);
    assert_eq!(of(on).current, whole.map(|f| f.current), "{loads:?}");
}

fn loads_of_dc_supplies(count: usize) -> Vec<novo_sim::psu::SupplyLoad> {
    let mut doc = Document::default();
    let (psu, _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let psu = put(tx, page, "iec/supplies/power_supply_dc", 0.0, &["L+", "L-"]);
            let lamp = put(tx, page, "iec/signalling/lamp", 40.0, &["X1", "X2"]);
            for (i, (name, kind)) in [("+24V", DcPositive), ("0V", DcNegative)]
                .iter()
                .enumerate()
            {
                let (p, _) = tx.ensure_potential(novo_core::PotentialSpec {
                    name: (*name).into(),
                    kind: *kind,
                    voltage: Some(if i == 0 { 24.0 } else { 0.0 }),
                })?;
                let f = feed(tx, page, 80.0 + i as f64 * 8.0, p);
                tx.connect(Endpoint::pin(f, 1), Endpoint::pin(psu, i as u16))?;
                for n in 1..count {
                    let more = put(
                        tx,
                        page,
                        "iec/supplies/power_supply_dc",
                        120.0 * n as f64 + i as f64 * 8.0,
                        &["L+", "L-"],
                    );
                    tx.connect(Endpoint::pin(f, 1), Endpoint::pin(more, i as u16))?;
                }
                tx.connect(Endpoint::pin(psu, i as u16), Endpoint::pin(lamp, i as u16))?;
            }
            Ok(psu)
        })
        .unwrap();
    let project = doc.project();
    let netlist = project.netlist();
    let none = BTreeSet::new();
    let poles = PoleState::all_open();
    let settled = settle(project, &netlist, &poles, &none, &none);
    let analysis = novo_sim::network::analyse(project, &netlist, &poles);
    let loads = novo_sim::psu::loading(project, &netlist, &settled, &analysis);
    assert_eq!(loads.len(), count);
    assert!(loads.iter().any(|l| l.symbol == psu));
    loads
}

/// A drive whose drawn run input is not fed stands, whatever its mains does.
#[test]
fn a_drive_without_its_run_command_stands() {
    let standing = |run: bool| {
        let mut doc = Document::default();
        let (drive, q) = doc
            .transact("Draw", |tx| {
                let page = tx.add_page("1")?;
                let device = tx.add_device(novo_core::DeviceTag::product("U1"), "")?;
                let pins = ["L1", "L2", "L3", "DI1", "U", "V", "W"]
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
                for (i, name) in ["L1", "L2", "L3"].iter().enumerate() {
                    let p = tx.add_potential(*name, Line)?;
                    let f = feed(tx, page, i as f64 * 8.0, p);
                    tx.connect(Endpoint::pin(f, 1), Endpoint::pin(drive, i as u16))?;
                }
                let supply = tx.add_potential("24V", DcPositive)?;
                let f = feed(tx, page, 100.0, supply);
                let q = put(tx, page, "iec/contacts/no", 110.0, &["1", "2"]);
                tx.update::<novo_core::SymbolInstance>(q, |s| s.pass_through = vec![vec![0, 1]])?;
                let di = tx.add_potential("U1:DI1", novo_core::PotentialKind::Signal)?;
                let input = feed(tx, page, 120.0, di);
                tx.connect(Endpoint::pin(f, 1), Endpoint::pin(q, 0))?;
                tx.connect(Endpoint::pin(q, 1), Endpoint::pin(input, 0))?;
                Ok((drive, q))
            })
            .unwrap()
            .0;
        let project = doc.project();
        let netlist = project.netlist();
        let none = BTreeSet::new();
        let mut poles = PoleState::all_open();
        poles.set(q, 0, run);
        let settled = settle(project, &netlist, &poles, &none, &none);
        assert_eq!(
            novo_sim::softstart::drives_powered(project, &netlist, &settled),
            [drive]
        );
        !novo_sim::softstart::drives_standing(project, &netlist, &settled).is_empty()
    };
    assert!(standing(false));
    assert!(!standing(true));
}
