//! Cogs: device behaviour from a `.cog.toml` and a Structured Text program,
//! running against a drawn circuit. The acceptance case is a PNOZ X3P style
//! safety relay: dual channel, monitored start.

use std::collections::BTreeSet;

use novo_core::{
    DeviceId, DeviceTag, Document, Endpoint, Pin, Placement, Point, PotentialKind, SymbolId,
    SymbolRole, Tx, Value,
};
use novo_sim::cog::{COG_KEY, Cog, CogBench};
use novo_sim::{Clock, Faults, PoleState, loads_on};

const TOML: &str = include_str!("../cog_data/pnoz-x3p.cog.toml");
const ST: &str = include_str!("../cog_data/pnoz-x3p.st");

const PINS: [&str; 21] = [
    "A1", "A2", "S11", "S12", "S21", "S22", "S31", "S32", "S33", "S34", "Y30", "Y31", "Y32", "13",
    "14", "23", "24", "33", "34", "41", "42",
];

fn pin_of(name: &str) -> u16 {
    PINS.iter().position(|p| *p == name).unwrap() as u16
}

struct Plant {
    doc: Document,
    #[allow(dead_code)]
    relay: DeviceId,
    estop1: SymbolId,
    estop2: SymbolId,
    start: SymbolId,
    lamp_main: SymbolId,
    lamp_aux: SymbolId,
    lamp_status: SymbolId,
}

fn contact(tx: &mut Tx<'_>, page: novo_core::PageId, key: &str, y: f64) -> SymbolId {
    let pins = vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)];
    let id = tx
        .place_symbol(
            page,
            key,
            Placement::at(Point::new(100.0, y)),
            pins,
            SymbolRole::Unassigned,
        )
        .unwrap();
    tx.update::<novo_core::SymbolInstance>(id, |s| s.pass_through = vec![vec![0, 1]])
        .unwrap();
    id
}

fn load(tx: &mut Tx<'_>, page: novo_core::PageId, y: f64, tag: &str) -> SymbolId {
    let d = tx.add_device(DeviceTag::product(tag), "").unwrap();
    tx.place_symbol(
        page,
        "t/lamp",
        Placement::at(Point::new(200.0, y)),
        vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)],
        SymbolRole::Device {
            device: d,
            main: true,
        },
    )
    .unwrap()
}

fn plant() -> Plant {
    plant_with(true)
}

/// `poles`: the relay symbol draws its contacts as poles; without, it is a block symbol.
fn plant_with(poles: bool) -> Plant {
    let mut doc = Document::default();
    let (p, _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let v24 = tx.add_potential("24V", PotentialKind::DcPositive)?;
            let v0 = tx.add_potential("0V", PotentialKind::DcNegative)?;
            let relay = tx.add_device(DeviceTag::product("K1"), "")?;
            tx.set_property(
                relay,
                COG_KEY,
                Some(Value::Text("pnoz-x3p.cog.toml".into())),
            )?;
            let pins = PINS
                .iter()
                .enumerate()
                .map(|(i, n)| Pin::new(*n, 0.0, i as f64 * 8.0))
                .collect();
            let k = tx.place_symbol(
                page,
                "t/safety_relay",
                Placement::at(Point::new(0.0, 0.0)),
                pins,
                SymbolRole::Device {
                    device: relay,
                    main: true,
                },
            )?;
            let groups = [("13", "14"), ("23", "24"), ("33", "34"), ("41", "42")]
                .iter()
                .map(|(a, b)| vec![pin_of(a), pin_of(b)])
                .collect();
            if poles {
                tx.update::<novo_core::SymbolInstance>(k, |s| s.pass_through = groups)?;
            }
            let feed = |tx: &mut Tx<'_>, y, p| {
                tx.place_symbol(
                    page,
                    "t/feed",
                    Placement::at(Point::new(300.0, y)),
                    vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 0.0)],
                    SymbolRole::PotentialFeed { potential: p },
                )
            };
            let f24 = feed(tx, 0.0, v24)?;
            let f0 = feed(tx, 10.0, v0)?;
            let p24 = Endpoint::pin(f24, 1);
            let p0 = Endpoint::pin(f0, 1);
            let k_pin = |n: &str| Endpoint::pin(k, pin_of(n));
            for n in ["A1", "Y31", "13", "41"] {
                tx.connect(p24, k_pin(n))?;
            }
            for n in ["A2", "Y30"] {
                tx.connect(p0, k_pin(n))?;
            }
            let estop1 = contact(tx, page, "t/contact/nc", 20.0);
            let estop2 = contact(tx, page, "t/contact/nc", 30.0);
            let start = contact(tx, page, "t/contact/no", 40.0);
            tx.connect(k_pin("S11"), Endpoint::pin(estop1, 0))?;
            tx.connect(Endpoint::pin(estop1, 1), k_pin("S12"))?;
            tx.connect(k_pin("S21"), Endpoint::pin(estop2, 0))?;
            tx.connect(Endpoint::pin(estop2, 1), k_pin("S22"))?;
            tx.connect(k_pin("S31"), k_pin("S32"))?;
            tx.connect(k_pin("S33"), Endpoint::pin(start, 0))?;
            tx.connect(Endpoint::pin(start, 1), k_pin("S34"))?;
            let lamp_main = load(tx, page, 50.0, "H1");
            let lamp_aux = load(tx, page, 60.0, "H2");
            let lamp_status = load(tx, page, 70.0, "H3");
            tx.connect(k_pin("14"), Endpoint::pin(lamp_main, 0))?;
            tx.connect(k_pin("42"), Endpoint::pin(lamp_aux, 0))?;
            tx.connect(k_pin("Y32"), Endpoint::pin(lamp_status, 0))?;
            for l in [lamp_main, lamp_aux, lamp_status] {
                tx.connect(Endpoint::pin(l, 1), p0)?;
            }
            Ok(Plant {
                doc: Document::default(),
                relay,
                estop1,
                estop2,
                start,
                lamp_main,
                lamp_aux,
                lamp_status,
            })
        })
        .unwrap();
    Plant { doc, ..p }
}

struct Rig<'a> {
    plant: &'a Plant,
    bench: CogBench,
    netlist: std::sync::Arc<novo_core::Netlist>,
    hand: PoleState,
    clock: Clock,
    held: BTreeSet<SymbolId>,
    last: Option<novo_sim::Settled>,
}

impl<'a> Rig<'a> {
    fn new(plant: &'a Plant) -> Rig<'a> {
        Rig::with(
            plant,
            Cog::from_texts("pnoz-x3p.cog.toml", TOML, ST).unwrap(),
        )
    }

    fn with(plant: &'a Plant, cog: Cog) -> Rig<'a> {
        let project = plant.doc.project();
        let mut bench = CogBench::new();
        bench.sync(project, &|_| Ok(cog.clone()));
        let mut hand = PoleState::all_open();
        hand.set_all(project, plant.estop1, true);
        hand.set_all(project, plant.estop2, true);
        Rig {
            plant,
            bench,
            netlist: project.netlist(),
            hand,
            clock: Clock::new(),
            held: BTreeSet::new(),
            last: None,
        }
    }

    fn run(&mut self, seconds: f64) {
        self.run_in_steps(seconds, 0.02);
    }

    fn run_in_steps(&mut self, seconds: f64, step: f64) {
        for _ in 0..(seconds / step).round() as usize {
            let s = self.bench.run(
                self.plant.doc.project(),
                &self.netlist,
                &self.hand,
                &BTreeSet::new(),
                &self.held,
                &mut self.clock,
                &Faults::default(),
                step,
            );
            self.held = s.energized.clone();
            self.last = Some(s);
        }
    }

    fn set(&mut self, symbol: SymbolId, closed: bool) {
        self.hand.set_all(self.plant.doc.project(), symbol, closed);
    }

    fn lit(&self, lamp: SymbolId) -> bool {
        let s = self.last.as_ref().unwrap();
        loads_on(self.plant.doc.project(), &self.netlist, &s.solution).contains(&lamp)
    }
}

#[test]
fn the_sample_model_loads_strictly() {
    let cog = Cog::from_texts("pnoz-x3p.cog.toml", TOML, ST).unwrap();
    assert_eq!(cog.spec.inputs.len(), 5);
    assert_eq!(cog.spec.outputs.len(), 3);
}

#[test]
fn a_monitored_start_needs_a_healthy_scan_with_the_start_loop_open() {
    let plant = plant();
    let mut rig = Rig::new(&plant);
    rig.run(0.2);
    assert!(rig.bench.issues().is_empty(), "{:?}", rig.bench.issues());
    assert!(!rig.lit(plant.lamp_main), "safety contacts open at rest");
    assert!(rig.lit(plant.lamp_aux), "auxiliary 41-42 closed at rest");
    assert!(!rig.lit(plant.lamp_status));
    rig.set(plant.start, true);
    rig.run(0.2);
    assert!(rig.lit(plant.lamp_main), "13-14 closed once started");
    assert!(!rig.lit(plant.lamp_aux), "41-42 opened");
    assert!(rig.lit(plant.lamp_status), "Y32 driven while active");
    rig.set(plant.start, false);
    rig.run(0.2);
    assert!(rig.lit(plant.lamp_main));
    rig.set(plant.estop1, false);
    rig.run(0.2);
    assert!(!rig.lit(plant.lamp_main));
    assert!(rig.lit(plant.lamp_aux));
    assert!(!rig.lit(plant.lamp_status));
    rig.set(plant.estop1, true);
    rig.run(0.2);
    assert!(!rig.lit(plant.lamp_main), "needs a start");
    rig.set(plant.start, true);
    rig.run(0.2);
    assert!(rig.lit(plant.lamp_main), "start after a healthy scan works");
}

#[test]
fn a_start_loop_closed_before_the_channels_are_healthy_does_not_start() {
    let plant = plant();
    let mut rig = Rig::new(&plant);
    rig.set(plant.estop2, false);
    rig.set(plant.start, true);
    rig.run(0.3);
    rig.set(plant.estop2, true);
    rig.run(0.3);
    assert!(
        !rig.lit(plant.lamp_main),
        "a start jammed shut must not start the relay"
    );
    rig.set(plant.start, false);
    rig.run(0.1);
    rig.set(plant.start, true);
    rig.run(0.1);
    assert!(rig.lit(plant.lamp_main));
}

#[test]
fn a_block_symbol_without_drawn_contacts_still_switches() {
    // The built-in safety relay is a block: its 13-14 is no pole of the symbol.
    let plant = plant_with(false);
    let mut rig = Rig::new(&plant);
    rig.run(0.2);
    assert!(rig.bench.issues().is_empty(), "{:?}", rig.bench.issues());
    assert!(!rig.lit(plant.lamp_main));
    assert!(rig.lit(plant.lamp_aux), "41-42 closed at rest");
    rig.set(plant.start, true);
    rig.run(0.2);
    assert!(
        rig.lit(plant.lamp_main),
        "13-14 closed through the cog's own link"
    );
    assert!(!rig.lit(plant.lamp_aux));
    assert!(rig.lit(plant.lamp_status));
    rig.set(plant.estop1, false);
    rig.run(0.2);
    assert!(!rig.lit(plant.lamp_main));
    assert!(rig.lit(plant.lamp_aux));
}

/// A live view that runs faster than the clock steps up to a second at a time: the program's timers
/// keep up.
#[test]
fn a_long_step_counts_in_full_for_the_programs_timers() {
    let toml = "[behavior]\nkind = \"plc_program\"\nprogram = \"late.st\"\n\n[behavior.inputs]\n\
                \"%IX0.0\" = { sense = \"powered\", terminals = [\"A1\", \"A2\"] }\n\n[behavior.outputs]\n\
                \"%QX0.0\" = { action = \"switch_contacts\", pairs = [[\"13\", \"14\"]], rest = \"open\" }\n";
    let st = "PROGRAM Late\nVAR\n on AT %IX0.0 : BOOL;\n out AT %QX0.0 : BOOL;\n t : TON;\nEND_VAR\n\
              t(IN := on, PT := T#4500ms);\nout := t.Q;\nEND_PROGRAM\n";
    let plant = plant();
    for step in [0.02, 0.1, 0.25, 1.0] {
        let mut rig = Rig::with(&plant, Cog::from_texts("late.cog.toml", toml, st).unwrap());
        rig.run_in_steps(4.0, step);
        assert!(!rig.lit(plant.lamp_main), "steps of {step} s: too early");
        rig.run_in_steps(1.0, step);
        assert!(rig.lit(plant.lamp_main), "steps of {step} s: late");
    }
}
