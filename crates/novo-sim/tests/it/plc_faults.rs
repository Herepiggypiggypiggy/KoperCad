//! PLC channel faults on a program running against a drawn circuit: the controller reads push
//! buttons through its input channels and switches a contactor through its
//! output channel, which closes a contact that lights a lamp.

use std::collections::BTreeSet;

use novo_core::{
    DeviceTag, Document, Endpoint, Pin, Placement, Point, PotentialKind, SymbolId, SymbolRole, Tx,
};
use novo_sim::inject::{Defect, DefectSet};
use novo_sim::program::{Bench, ClosedLoop, IoMap, Program};
use novo_sim::{PoleState, loads_on};

fn put(
    tx: &mut Tx<'_>,
    page: novo_core::PageId,
    key: &str,
    y: f64,
    pins: usize,
    role: SymbolRole,
) -> SymbolId {
    let pins = (0..pins)
        .map(|i| Pin::new(format!("{}", i + 1), 0.0, i as f64 * 8.0))
        .collect();
    let id = tx
        .place_symbol(page, key, Placement::at(Point::new(0.0, y)), pins, role)
        .unwrap();
    if key.contains("contact") {
        tx.update::<novo_core::SymbolInstance>(id, |s| s.pass_through = vec![vec![0, 1]])
            .unwrap();
    }
    id
}

struct Plant {
    doc: Document,
    start: SymbolId,
    stop: SymbolId,
    contactor: SymbolId,
    lamp: SymbolId,
    map: IoMap,
}

/// 24 V -> START (NO) -> DI0; 24 V -> STOP (NC, wired for wire-break safety)
/// -> DI1; DQ0 -> coil K1 -> 0 V; 24 V -> K1 contact -> lamp H1 -> 0 V.
fn plant() -> Plant {
    let mut doc = Document::default();
    let (p, _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let v24 = tx.add_potential("24V", PotentialKind::DcPositive)?;
            let v0 = tx.add_potential("0V", PotentialKind::DcNegative)?;
            let plc = tx.add_device(DeviceTag::product("A1"), "")?;
            let k1 = tx.add_device(DeviceTag::product("K1"), "")?;
            let s1 = tx.add_device(DeviceTag::product("S1"), "")?;
            let s2 = tx.add_device(DeviceTag::product("S2"), "")?;
            let h1 = tx.add_device(DeviceTag::product("H1"), "")?;
            let dev = |device, main| SymbolRole::Device { device, main };
            let feed = |tx: &mut Tx<'_>, y, p| {
                put(
                    tx,
                    page,
                    "t/feed",
                    y,
                    2,
                    SymbolRole::PotentialFeed { potential: p },
                )
            };
            let f24 = feed(tx, 0.0, v24);
            let f0 = feed(tx, 10.0, v0);
            let start = put(tx, page, "t/contact/no", 20.0, 2, dev(s1, true));
            let stop = put(tx, page, "t/contact/nc", 30.0, 2, dev(s2, true));
            let di0 = put(tx, page, "iec/plc/digital_input", 40.0, 1, dev(plc, false));
            let di1 = put(tx, page, "iec/plc/digital_input", 50.0, 1, dev(plc, false));
            let dq0 = put(tx, page, "iec/plc/digital_output", 60.0, 1, dev(plc, false));
            let coil = put(tx, page, "t/coil", 70.0, 2, dev(k1, true));
            let k1c = put(tx, page, "t/contact/no", 80.0, 2, dev(k1, false));
            let lamp = put(tx, page, "t/lamp", 90.0, 2, dev(h1, true));
            for (id, name) in [(di0, "I0.0"), (di1, "I0.1"), (dq0, "Q0.0")] {
                tx.update::<novo_core::SymbolInstance>(id, |s| s.pins[0].name = name.into())?;
            }
            tx.connect(Endpoint::pin(f24, 1), Endpoint::pin(start, 0))?;
            tx.connect(Endpoint::pin(f24, 1), Endpoint::pin(stop, 0))?;
            tx.connect(Endpoint::pin(f24, 1), Endpoint::pin(k1c, 0))?;
            tx.connect(Endpoint::pin(start, 1), Endpoint::pin(di0, 0))?;
            tx.connect(Endpoint::pin(stop, 1), Endpoint::pin(di1, 0))?;
            tx.connect(Endpoint::pin(dq0, 0), Endpoint::pin(coil, 0))?;
            tx.connect(Endpoint::pin(coil, 1), Endpoint::pin(f0, 1))?;
            tx.connect(Endpoint::pin(k1c, 1), Endpoint::pin(lamp, 0))?;
            tx.connect(Endpoint::pin(lamp, 1), Endpoint::pin(f0, 1))?;
            let mut map = IoMap::new();
            assert!(map.add_input("%IX0.0", di0));
            assert!(map.add_input("%I0.1", di1));
            assert!(map.add_output("Q0.0", dq0));
            Ok(Plant {
                doc: Document::default(),
                start,
                stop,
                contactor: coil,
                lamp,
                map,
            })
        })
        .unwrap();
    Plant { doc, ..p }
}

struct Run<'a> {
    plant: &'a Plant,
    sim: ClosedLoop,
    netlist: std::sync::Arc<novo_core::Netlist>,
    hand: PoleState,
    defects: DefectSet,
}

impl<'a> Run<'a> {
    fn new(plant: &'a Plant, program: &str) -> Run<'a> {
        let bench = Bench::new(Program::parse(program).unwrap(), plant.map.clone());
        let project = plant.doc.project();
        let mut hand = PoleState::all_open();
        // The stop button is normally closed.
        hand.set_all(project, plant.stop, true);
        Run {
            plant,
            sim: ClosedLoop::new(bench),
            netlist: project.netlist(),
            hand,
            defects: DefectSet::new(),
        }
    }

    fn run(&mut self, seconds: f64) {
        let project = self.plant.doc.project();
        let prepared = self.defects.prepare(project);
        for _ in 0..(seconds / 0.02).round() as usize {
            self.sim.step_faulted(
                prepared.project(project),
                prepared.netlist(),
                &self.hand,
                &BTreeSet::new(),
                0.02,
                prepared.faults(),
            );
        }
    }

    fn with(mut self, defect: Defect) -> Self {
        self.defects.inject(defect);
        self
    }

    fn coil(&self) -> bool {
        self.sim
            .settled()
            .is_some_and(|s| s.energized.contains(&self.plant.contactor))
    }

    fn lamp(&self) -> bool {
        let s = self.sim.settled().unwrap();
        loads_on(self.plant.doc.project(), &self.netlist, &s.solution).contains(&self.plant.lamp)
    }

    fn hold(&mut self, start: bool, stop_pressed: bool) {
        let project = self.plant.doc.project();
        self.hand.set_all(project, self.plant.start, start);
        self.hand.set_all(project, self.plant.stop, !stop_pressed);
    }
}

const SEAL: &str = r#"
VAR
    start   AT %IX0.0 : BOOL;
    stop_ok AT %IX0.1 : BOOL;
    k1      AT %QX0.0 : BOOL;
END_VAR
RUNG "Contactor K1" { [start] | [k1] } -- [stop_ok] -- (k1);
"#;

fn at(pin: &str) -> String {
    format!("-A1:{pin}")
}

#[test]
fn a_dead_output_never_drives_the_contactor() {
    let plant = plant();
    let mut r = Run::new(&plant, SEAL).with(Defect::PlcOutputDead { at: at("Q0.0") });
    r.hold(true, false);
    r.run(0.5);
    assert!(
        !r.coil() && !r.lamp(),
        "the program asked, the channel did nothing"
    );
}

#[test]
fn a_stuck_output_drives_the_contactor_whatever_the_program_says() {
    let plant = plant();
    let mut r = Run::new(&plant, SEAL).with(Defect::PlcOutputStuckOn { at: at("Q0.0") });
    r.run(0.5);
    assert!(r.coil() && r.lamp(), "nobody pressed start");
    r.hold(false, true);
    r.run(0.5);
    assert!(r.coil(), "and stop does not drop it");
}

#[test]
fn a_dead_input_hides_the_start_button() {
    let plant = plant();
    let mut r = Run::new(&plant, SEAL).with(Defect::PlcInputDead { at: at("I0.0") });
    r.hold(true, false);
    r.run(0.5);
    assert!(!r.coil(), "the button closes but the channel reads off");
}

#[test]
fn a_dead_stop_input_reads_the_stop_circuit_as_broken() {
    let plant = plant();
    let mut r = Run::new(&plant, SEAL).with(Defect::PlcInputDead { at: at("I0.1") });
    r.hold(true, false);
    r.run(0.5);
    assert!(
        !r.coil(),
        "an NC stop channel that reads off looks like a pressed stop"
    );
}

#[test]
fn a_stuck_input_reads_on_with_nothing_pressed() {
    let plant = plant();
    let mut r = Run::new(&plant, SEAL).with(Defect::PlcInputStuckOn { at: at("I0.0") });
    r.run(0.5);
    assert!(r.coil(), "the channel says start is pressed");
}

/// Naming only the card (`-A1`) fails every channel of it: a card that lost its supply or its
/// common takes all its channels with it, as a real one does.
#[test]
fn a_fault_on_the_card_takes_every_channel_of_it() {
    let plant = plant();
    let mut r = Run::new(&plant, SEAL).with(Defect::PlcOutputStuckOn {
        at: "-A1".to_owned(),
    });
    r.run(0.5);
    assert!(
        r.coil(),
        "the whole output side drives, nobody pressed start"
    );

    let mut r = Run::new(&plant, SEAL).with(Defect::PlcInputDead {
        at: "-A1".to_owned(),
    });
    r.hold(true, false);
    r.run(0.5);
    assert!(!r.coil(), "no input of the card reads anything");

    let mut r = Run::new(&plant, SEAL).with(Defect::PlcOutputDead {
        at: "-A1".to_owned(),
    });
    r.hold(true, false);
    r.run(0.5);
    assert!(!r.coil(), "no output of the card drives its pin");
}

#[test]
fn a_fault_on_a_pin_that_is_not_a_channel_is_reported() {
    let plant = plant();
    let set = {
        let mut s = DefectSet::new();
        s.inject(Defect::PlcOutputDead { at: at("I0.0") });
        s
    };
    let prepared = set.prepare(plant.doc.project());
    assert_eq!(prepared.problems.len(), 1, "{:?}", prepared.problems);
    assert!(prepared.problems[0].contains("not a PLC output"));
}

#[test]
fn healthy_plant_is_unchanged_by_the_faulted_step() {
    let plant = plant();
    let mut r = Run::new(&plant, SEAL);
    r.hold(true, false);
    r.run(0.5);
    assert!(r.coil() && r.lamp());
}
