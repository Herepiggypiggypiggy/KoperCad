//! The meter readings of the Live view (`novo_sim::measure`) on the motor starter example.

use std::collections::BTreeSet;

use novo_core::{Document, Endpoint, Project};
use novo_sim::inject::{Defect, DefectKind, DefectSet, pin_endpoints};
use novo_sim::measure::{Quantity, Reading, take};
use novo_sim::{Clock, PoleState, rest_state, settle_faulted};

struct Bench {
    doc: Document,
    manual: PoleState,
    defects: DefectSet,
    held: BTreeSet<novo_core::SymbolId>,
}

impl Bench {
    fn new() -> Bench {
        let mut doc = Document::default();
        novo_tests::motor_starter(&mut doc).expect("fixture");
        // The supply as the shipped examples state it (the fixture leaves the numbers out).
        let wanted: Vec<_> = doc
            .project()
            .potentials()
            .filter_map(|p| match (p.kind, p.name.as_str()) {
                (novo_core::PotentialKind::Line, "L1" | "L2" | "L3") => Some((p.id, 400.0)),
                (novo_core::PotentialKind::Line, "L") => Some((p.id, 230.0)),
                _ => None,
            })
            .collect();
        doc.transact("voltages", |tx| {
            for (id, v) in wanted {
                tx.update::<novo_core::Potential>(id, |p| p.voltage = Some(v))?;
            }
            Ok(())
        })
        .expect("voltages");
        let manual = rest_state(doc.project());
        Bench {
            doc,
            manual,
            defects: DefectSet::new(),
            held: BTreeSet::new(),
        }
    }

    fn pin(&self, text: &str) -> Endpoint {
        pin_endpoints(self.doc.project(), text)
            .unwrap_or_else(|e| panic!("{text}: {e}"))
            .remove(0)
    }

    fn press(&mut self, tag: &str, closed: bool) {
        let project = self.doc.project();
        let device = project
            .devices()
            .find(|d| d.tag.to_string().ends_with(tag))
            .unwrap()
            .id;
        let symbol = project.symbols_of_device(device)[0].id;
        let mut manual = self.manual.clone();
        manual.set(symbol, 0, closed);
        self.manual = manual;
    }

    /// What the Live view says the point at `pin` carries.
    fn live(&self, pin: Endpoint) -> novo_sim::Live {
        let project = self.doc.project();
        let prepared = self.defects.prepare(project);
        let settled = settle_faulted(
            prepared.project(project),
            prepared.netlist(),
            &self.manual,
            &BTreeSet::new(),
            &self.held,
            &mut Clock::default(),
            prepared.faults(),
        );
        settled.solution.of(prepared.netlist(), pin).clone()
    }

    fn read(&mut self, q: Quantity, a: &str, b: Option<&str>) -> Reading {
        let project: &Project = self.doc.project();
        let prepared = self.defects.prepare(project);
        let (p, netlist, faults) = (
            prepared.project(project),
            prepared.netlist().clone(),
            prepared.faults().clone(),
        );
        let mut clock = Clock::default();
        let mut settled = settle_faulted(
            p,
            &netlist,
            &self.manual,
            &BTreeSet::new(),
            &self.held,
            &mut clock,
            &faults,
        );
        // The seal-in holds after the button is let go.
        for _ in 0..3 {
            settled = settle_faulted(
                p,
                &netlist,
                &self.manual,
                &BTreeSet::new(),
                &settled.energized,
                &mut clock,
                &faults,
            );
        }
        self.held = settled.energized.clone();
        let (ea, eb) = (self.pin(a), b.map(|b| self.pin(b)));
        take(
            p,
            &netlist,
            &settled,
            &self.manual,
            &faults,
            &BTreeSet::new(),
            q,
            ea,
            eb,
        )
    }
}

fn volts(r: &Reading) -> f64 {
    assert!(!r.open, "{}", r.text);
    r.magnitude()
}

#[test]
fn a_plant_at_rest_reads_supply_on_the_incoming_side_and_nothing_across_the_closed_stop() {
    let mut b = Bench::new();
    let supply = b.read(Quantity::Voltage, "-F1:1", Some("-F1:3"));
    assert!(
        volts(&supply) > 380.0 && volts(&supply) < 420.0,
        "{}",
        supply.text
    );
    // Nothing is pressed: the coil has no voltage.
    let coil = b.read(Quantity::Voltage, "-K1:A1", Some("-K1:A2"));
    assert_eq!(volts(&coil), 0.0, "{}", coil.text);
    // The open start button has the control voltage across it: the coil gives the other side a
    // path to the neutral, as in a real plant.
    let across = b.read(Quantity::Voltage, "-S1:13", Some("-S1:14"));
    println!("across the open start button: {}", across.text);
    assert!(volts(&across) > 100.0, "{}", across.text);
}

#[test]
fn holding_start_puts_the_control_voltage_on_the_coil_and_current_in_the_motor_leg() {
    let mut b = Bench::new();
    b.press("-S1", true);
    let coil = b.read(Quantity::Voltage, "-K1:A1", Some("-K1:A2"));
    println!("coil: {}", coil.text);
    assert!(volts(&coil) > 100.0, "{}", coil.text);
    let across = b.read(Quantity::Voltage, "-S1:13", Some("-S1:14"));
    assert!(volts(&across) < 1.0, "{}", across.text);
    let leg = b.read(Quantity::Current, "-K1:2", None);
    println!("motor leg: {}", leg.text);
    assert!(leg.value > 0.5, "{}", leg.text);
    // The incoming side of the starter carries the same current; the control fuse leg carries the
    // coil's, which is far smaller.
    let fuse = b.read(Quantity::Current, "-F3:1", None);
    println!("control fuse: {}", fuse.text);
    assert!(fuse.value < leg.value);
    b.press("-S1", false);
    // The seal-in holds it after the button is let go.
    let held = b.read(Quantity::Current, "-K1:2", None);
    assert!(held.value > 0.5, "{}", held.text);
}

#[test]
fn resistance_reads_contacts_open_closed_and_windings_with_the_supply_isolated() {
    let mut b = Bench::new();
    // The stop button is a closed break contact; the start button is open until pressed.
    let stop = b.read(Quantity::Resistance, "-S0:11", Some("-S0:12"));
    assert!(stop.beep && !stop.open, "{}", stop.text);
    let start = b.read(Quantity::Resistance, "-S1:13", Some("-S1:14"));
    assert!(start.open && start.text == "OL", "{}", start.text);
    b.press("-S1", true);
    let start = b.read(Quantity::Resistance, "-S1:13", Some("-S1:14"));
    assert!(start.beep, "{}", start.text);
    b.press("-S1", false);
    // The coil is a winding: a finite value that does not beep.
    let coil = b.read(Quantity::Resistance, "-K1:A1", Some("-K1:A2"));
    println!("coil winding: {}", coil.text);
    assert!(
        !coil.open && !coil.beep && coil.value > 30.0,
        "{}",
        coil.text
    );
    // The motor reads a few ohms between two terminals.
    let motor = b.read(Quantity::Resistance, "-M1:U1", Some("-M1:V1"));
    println!("motor winding: {}", motor.text);
    assert!(
        !motor.open && motor.value > 0.05 && motor.value < 100.0,
        "{}",
        motor.text
    );
    // The main contacts are open with the coil released.
    let main = b.read(Quantity::Resistance, "-K1:1", Some("-K1:2"));
    assert!(main.open, "{}", main.text);
}

#[test]
fn a_welded_contact_and_a_cut_conductor_show_in_the_readings() {
    let mut b = Bench::new();
    b.defects.inject(DefectKind::ContactWelded.build("-K1", ""));
    let main = b.read(Quantity::Resistance, "-K1:1", Some("-K1:2"));
    assert!(
        main.beep,
        "a welded main contact has continuity: {}",
        main.text
    );
    let leg = b.read(Quantity::Current, "-K1:2", None);
    assert!(leg.value > 0.5, "the motor runs on its own: {}", leg.text);
    b.defects.clear_all();
    b.defects.inject(novo_sim::inject::Defect::ConductorOpen {
        at: "-K1:2".to_owned(),
    });
    let cut = b.read(Quantity::Resistance, "-K1:1", Some("-M1:U1"));
    assert!(cut.open, "{}", cut.text);
}

#[test]
fn a_lost_phase_reads_nothing_on_that_phase() {
    let mut b = Bench::new();
    b.defects.inject(novo_sim::inject::Defect::PhaseLost {
        potential: "L2".to_owned(),
    });
    let line = b.read(Quantity::Voltage, "-F1:3", Some("-F1:5"));
    println!("L2-L3 with L2 lost: {} {}", line.text, line.note);
    // L1 to L3 is still there, L2 to L3 is not: a phase-to-phase voltage of the lost phase falls
    // to its neighbour's phase voltage at most.
    let ok = b.read(Quantity::Voltage, "-F1:1", Some("-F1:5"));
    assert!(volts(&ok) > 380.0, "{}", ok.text);
    assert!(volts(&line) < 250.0, "{}", line.text);
}

#[test]
fn an_earth_fault_shows_its_current_on_the_conductors_that_feed_it() {
    let mut b = Bench::new();
    let healthy = b.read(Quantity::Current, "-F1:1", None);
    assert!(healthy.value < 1.0, "{}", healthy.text);
    b.defects.inject(novo_sim::inject::Defect::EarthFault {
        at: "-F1:2".to_owned(),
    });
    let feed = b.read(Quantity::Current, "-F1:1", None);
    // A hard fault through one ohm from a 230 V phase: far above any load.
    assert!(feed.value > 100.0, "{}", feed.text);
    assert!(feed.note.contains("fault"), "{}", feed.note);
    // A conductor the fault does not touch still reads its own load only.
    let other = b.read(Quantity::Current, "-F1:5", None);
    assert!(other.value < feed.value / 10.0, "{}", other.text);
}

#[test]
fn resistance_to_protective_earth_reads_an_injected_earth_fault_and_leak() {
    let mut b = Bench::new();
    // A healthy motor: no path from a winding to earth.
    let healthy = b.read(Quantity::Resistance, "-M1:U1", Some("-M1:PE"));
    assert!(healthy.open, "{}", healthy.text);
    // A hard earth fault is a one ohm path: continuity.
    b.defects.inject(novo_sim::inject::Defect::EarthFault {
        at: "-M1:U1".to_owned(),
    });
    let hard = b.read(Quantity::Resistance, "-M1:U1", Some("-M1:PE"));
    assert!(hard.beep && !hard.open, "{}", hard.text);
    assert!(hard.value < 2.0, "{}", hard.text);
    assert!(hard.note.contains("faults"), "{}", hard.note);
    // The other windings do not reach earth except through the motor winding (an estimate that
    // is far above the fault).
    let other = b.read(Quantity::Resistance, "-M1:V1", Some("-M1:PE"));
    assert!(other.value > hard.value, "{}", other.text);
    // A leak through a stated resistance reads that resistance.
    b.defects.clear_all();
    b.defects.inject(novo_sim::inject::Defect::EarthLeak {
        at: "-M1:U1".to_owned(),
        ohms: 10_000,
    });
    let leak = b.read(Quantity::Resistance, "-M1:U1", Some("-M1:PE"));
    assert!(!leak.open && !leak.beep, "{}", leak.text);
    assert!((leak.value - 10_000.0).abs() < 100.0, "{}", leak.text);
}

#[test]
fn an_overload_percent_scales_the_current_the_meter_reads() {
    let mut b = Bench::new();
    b.press("-S1", true);
    let normal = b.read(Quantity::Current, "-K1:2", None);
    assert!(normal.value > 1.0, "the motor runs: {}", normal.text);
    b.defects.inject(novo_sim::inject::Defect::Overload {
        device: "-M1".to_owned(),
        percent: 150,
    });
    let over = b.read(Quantity::Current, "-K1:2", None);
    let ratio = over.value / normal.value;
    assert!(
        (ratio - 1.5).abs() < 0.02,
        "{} -> {}",
        normal.text,
        over.text
    );
    assert!(over.note.contains("overload"), "{}", over.note);
}

#[test]
fn an_earth_leak_through_a_resistance_shows_its_current_on_the_feeding_conductor() {
    let mut b = Bench::new();
    b.defects.inject(novo_sim::inject::Defect::EarthLeak {
        at: "-F1:2".to_owned(),
        ohms: 1000,
    });
    // 230 V over 1 kohm is 0.23 A.
    let feed = b.read(Quantity::Current, "-F1:1", None);
    assert!(
        (feed.value - 0.23).abs() < 0.05,
        "{} ({})",
        feed.text,
        feed.value
    );
}

/// A short to a potential feeds nothing once that potential is gone: the Live view (and so the
/// meter's live-point warning) reads the point as dead.
#[test]
fn a_short_to_a_lost_potential_leaves_the_point_dead() {
    let mut b = Bench::new();
    b.defects.inject(Defect::ShortTo {
        at: "-K1:A1".into(),
        potential: "L1".into(),
    });
    let pin = b.pin("-K1:A1");
    assert!(
        !matches!(b.live(pin), novo_sim::Live::Dead),
        "{:?}",
        b.live(pin)
    );
    let lines: Vec<String> = b
        .doc
        .project()
        .potentials()
        .filter(|p| p.kind == novo_core::PotentialKind::Line)
        .map(|p| p.name.clone())
        .collect();
    for potential in lines {
        b.defects.inject(Defect::PhaseLost { potential });
    }
    assert!(
        matches!(b.live(pin), novo_sim::Live::Dead),
        "{:?}",
        b.live(pin)
    );
}

/// The other way round, a live pin shorted to a lost potential feeds that conductor: what hangs
/// on it is live.
#[test]
fn a_live_pin_shorted_to_a_lost_potential_feeds_the_conductor() {
    let mut b = Bench::new();
    b.press("-S1", true);
    b.defects.inject(Defect::PhaseLost {
        potential: "L".into(),
    });
    let coil = b.pin("-K1:A1");
    assert!(
        matches!(b.live(coil), novo_sim::Live::Dead),
        "{:?}",
        b.live(coil)
    );
    b.defects.inject(Defect::ShortTo {
        at: "-K1:3".into(),
        potential: "L".into(),
    });
    assert!(
        !matches!(b.live(coil), novo_sim::Live::Dead),
        "{:?}",
        b.live(coil)
    );

    // The same on a line: the incoming side of the lost L1 carries what the motor lead brings.
    let mut b = Bench::new();
    b.press("-S1", true);
    b.defects.inject(Defect::PhaseLost {
        potential: "L1".into(),
    });
    let incoming = b.pin("-K1:1");
    b.defects.inject(Defect::ShortTo {
        at: "-M1:V1".into(),
        potential: "L1".into(),
    });
    assert!(
        !matches!(b.live(incoming), novo_sim::Live::Dead),
        "{:?}",
        b.live(incoming)
    );
}
