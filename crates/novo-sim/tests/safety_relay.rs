//! The built-in safety relay model: a device with the `iec/safety/relay` symbol and no cog of its
//! own behaves like a two-channel safety relay with a monitored manual reset, discrepancy and
//! cross-circuit lock-out, feedback through the reset loop and optional delayed contacts.

use std::collections::BTreeSet;

use novo_core::{
    DeviceId, DeviceTag, Document, Endpoint, Pin, Placement, Point, PotentialKind, SymbolId,
    SymbolRole, Tx, Value,
};
use novo_sim::cog::{COG_KEY, CogBench, PARAM_PREFIX, builtin_name};
use novo_sim::{Clock, Faults, PoleState, loads_on};

const PINS: [&str; 15] = [
    "A1", "S34", "S11", "S12", "S21", "S22", "A2", "13", "14", "23", "24", "33", "34", "41", "42",
];

fn pin_of(name: &str) -> u16 {
    PINS.iter().position(|p| *p == name).unwrap() as u16
}

struct Plant {
    doc: Document,
    relay: DeviceId,
    supply: SymbolId,
    estop1: SymbolId,
    estop2: SymbolId,
    bridge: SymbolId,
    start: SymbolId,
    feedback: SymbolId,
    lamp_main: SymbolId,
    lamp_delayed: SymbolId,
    lamp_aux: SymbolId,
}

fn contact(tx: &mut Tx<'_>, page: novo_core::PageId, key: &str, y: f64) -> SymbolId {
    let id = tx
        .place_symbol(
            page,
            key,
            Placement::at(Point::new(100.0, y)),
            vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)],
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

fn plant(cog_property: Option<&str>, stop_delay: Option<f64>) -> Plant {
    let mut doc = Document::default();
    let (p, _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let v24 = tx.add_potential("24V", PotentialKind::DcPositive)?;
            let v0 = tx.add_potential("0V", PotentialKind::DcNegative)?;
            let relay = tx.add_device(DeviceTag::product("K1"), "")?;
            if let Some(c) = cog_property {
                tx.set_property(relay, COG_KEY, Some(Value::Text(c.into())))?;
            }
            if let Some(d) = stop_delay {
                tx.set_property(
                    relay,
                    &format!("{PARAM_PREFIX}stop_delay"),
                    Some(Value::Float(d)),
                )?;
            }
            let pins = PINS
                .iter()
                .enumerate()
                .map(|(i, n)| Pin::new(*n, 0.0, i as f64 * 8.0))
                .collect();
            let k = tx.place_symbol(
                page,
                "iec/safety/relay",
                Placement::at(Point::new(0.0, 0.0)),
                pins,
                SymbolRole::Device {
                    device: relay,
                    main: true,
                },
            )?;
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
            let supply = contact(tx, page, "t/contact/no", 10.0);
            tx.connect(p24, Endpoint::pin(supply, 0))?;
            tx.connect(Endpoint::pin(supply, 1), k_pin("A1"))?;
            tx.connect(p0, k_pin("A2"))?;
            let estop1 = contact(tx, page, "t/contact/nc", 20.0);
            let estop2 = contact(tx, page, "t/contact/nc", 30.0);
            let bridge = contact(tx, page, "t/contact/no", 40.0);
            tx.connect(k_pin("S11"), Endpoint::pin(estop1, 0))?;
            tx.connect(Endpoint::pin(estop1, 1), k_pin("S12"))?;
            tx.connect(k_pin("S21"), Endpoint::pin(estop2, 0))?;
            tx.connect(Endpoint::pin(estop2, 1), k_pin("S22"))?;
            tx.connect(k_pin("S11"), Endpoint::pin(bridge, 0))?;
            tx.connect(Endpoint::pin(bridge, 1), k_pin("S21"))?;
            // The reset loop: 24 V, the feedback contact, the reset button, S34.
            let feedback = contact(tx, page, "t/contact/nc", 50.0);
            let start = contact(tx, page, "t/contact/no", 60.0);
            tx.connect(p24, Endpoint::pin(feedback, 0))?;
            tx.connect(Endpoint::pin(feedback, 1), Endpoint::pin(start, 0))?;
            tx.connect(Endpoint::pin(start, 1), k_pin("S34"))?;
            for n in ["13", "33", "41"] {
                tx.connect(p24, k_pin(n))?;
            }
            let lamp_main = load(tx, page, 70.0, "H1");
            let lamp_delayed = load(tx, page, 80.0, "H2");
            let lamp_aux = load(tx, page, 90.0, "H3");
            tx.connect(k_pin("14"), Endpoint::pin(lamp_main, 0))?;
            tx.connect(k_pin("34"), Endpoint::pin(lamp_delayed, 0))?;
            tx.connect(k_pin("42"), Endpoint::pin(lamp_aux, 0))?;
            for l in [lamp_main, lamp_delayed, lamp_aux] {
                tx.connect(Endpoint::pin(l, 1), p0)?;
            }
            Ok(Plant {
                doc: Document::default(),
                relay,
                supply,
                estop1,
                estop2,
                bridge,
                start,
                feedback,
                lamp_main,
                lamp_delayed,
                lamp_aux,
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
    /// Supply on, both e-stops healthy (closed), feedback closed, reset not pressed.
    fn new(plant: &'a Plant) -> Rig<'a> {
        let mut rig = Rig::cold(plant, false);
        rig.run(0.1);
        rig
    }

    /// Before the first scan; `start_closed` has the reset loop shut from the start.
    fn cold(plant: &'a Plant, start_closed: bool) -> Rig<'a> {
        let project = plant.doc.project();
        let mut bench = CogBench::new();
        bench.sync(project, &|_| Err("no files".into()));
        let mut hand = PoleState::all_open();
        for s in [plant.supply, plant.estop1, plant.estop2, plant.feedback] {
            hand.set_all(project, s, true);
        }
        hand.set_all(project, plant.start, start_closed);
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
        for _ in 0..(seconds / 0.02).round() as usize {
            let s = self.bench.run(
                self.plant.doc.project(),
                &self.netlist,
                &self.hand,
                &BTreeSet::new(),
                &self.held,
                &mut self.clock,
                &Faults::default(),
                0.02,
            );
            self.held = s.energized.clone();
            self.last = Some(s);
        }
    }

    fn set(&mut self, symbol: SymbolId, closed: bool) {
        self.hand.set_all(self.plant.doc.project(), symbol, closed);
    }

    /// Press and release the reset button.
    fn reset(&mut self) {
        self.set(self.plant.start, true);
        self.run(0.2);
        self.set(self.plant.start, false);
        self.run(0.2);
    }

    fn lit(&self, lamp: SymbolId) -> bool {
        let s = self.last.as_ref().unwrap();
        loads_on(self.plant.doc.project(), &self.netlist, &s.solution).contains(&lamp)
    }

    fn on(&self) -> bool {
        self.lit(self.plant.lamp_main)
    }
}

#[test]
fn a_relay_symbol_binds_the_built_in_model_unless_the_device_opts_out() {
    let p = plant(None, None);
    assert_eq!(
        builtin_name(p.doc.project(), p.relay).as_deref(),
        Some("builtin:safety-relay")
    );
    let own = plant(Some("my.cog.toml"), None);
    assert_eq!(builtin_name(own.doc.project(), own.relay), None);
}

#[test]
fn it_waits_for_a_monitored_reset_and_does_not_start_on_its_own() {
    let plant = plant(None, None);
    let mut rig = Rig::new(&plant);
    rig.run(0.5);
    assert!(rig.bench.issues().is_empty(), "{:?}", rig.bench.issues());
    assert!(!rig.on(), "healthy channels alone do not start it");
    assert!(rig.lit(plant.lamp_aux), "41-42 closed at rest");
    // Pressing starts nothing: the relay starts when the button is released.
    rig.set(plant.start, true);
    rig.run(0.3);
    assert!(!rig.on(), "still held down");
    rig.set(plant.start, false);
    rig.run(0.2);
    assert!(rig.on(), "13-14 closed after press and release");
    assert!(!rig.lit(plant.lamp_aux), "41-42 opened");
}

#[test]
fn a_stop_never_restarts_by_itself() {
    let plant = plant(None, None);
    let mut rig = Rig::new(&plant);
    rig.reset();
    assert!(rig.on());
    rig.set(plant.estop1, false);
    rig.set(plant.estop2, false);
    rig.run(0.2);
    assert!(!rig.on());
    rig.set(plant.estop1, true);
    rig.set(plant.estop2, true);
    rig.run(1.0);
    assert!(!rig.on(), "releasing the e-stops must not restart");
    rig.reset();
    assert!(rig.on(), "a reset starts it again");
}

#[test]
fn a_bridged_reset_loop_never_starts_it() {
    let plant = plant(None, None);
    let mut rig = Rig::cold(&plant, true);
    rig.run(1.0);
    assert!(!rig.on(), "a reset closed from the start is no reset");
    rig.set(plant.start, false);
    rig.run(0.2);
    assert!(!rig.on());
    rig.reset();
    assert!(rig.on());
}

#[test]
fn a_reset_closed_while_a_channel_is_open_does_not_start_it() {
    let plant = plant(None, None);
    let mut rig = Rig::new(&plant);
    rig.set(plant.estop1, false);
    rig.set(plant.estop2, false);
    rig.set(plant.start, true);
    rig.run(0.3);
    rig.set(plant.estop1, true);
    rig.set(plant.estop2, true);
    rig.run(0.3);
    rig.set(plant.start, false);
    rig.run(0.3);
    assert!(!rig.on(), "the reset must close while the relay is ready");
}

#[test]
fn a_welded_channel_locks_the_relay_out_after_the_discrepancy_time() {
    let plant = plant(None, None);
    let mut rig = Rig::new(&plant);
    rig.reset();
    assert!(rig.on());
    // Channel 1 opens, channel 2 sticks closed: the outputs drop at once.
    rig.set(plant.estop1, false);
    rig.run(0.1);
    assert!(!rig.on(), "either channel opening drops the outputs");
    rig.run(0.6);
    // Channel 1 closes again: channel 2 never moved, so the relay is locked out.
    rig.set(plant.estop1, true);
    rig.run(0.3);
    rig.reset();
    assert!(!rig.on(), "a stuck channel keeps the relay locked out");
    // Both channels opening together clears it.
    rig.set(plant.estop1, false);
    rig.set(plant.estop2, false);
    rig.run(0.3);
    rig.set(plant.estop1, true);
    rig.set(plant.estop2, true);
    rig.run(0.3);
    rig.reset();
    assert!(rig.on());
}

#[test]
fn a_split_longer_than_the_discrepancy_time_locks_out_until_both_channels_open() {
    let plant = plant(None, None);
    let mut rig = Rig::new(&plant);
    // Channel 1 opens alone and stays open for longer than the window: lock-out.
    rig.set(plant.estop1, false);
    rig.run(1.0);
    rig.set(plant.estop1, true);
    rig.run(0.3);
    rig.reset();
    assert!(!rig.on(), "locked out: channel 2 never opened");
    // Opening both channels together clears the lock-out.
    rig.set(plant.estop1, false);
    rig.set(plant.estop2, false);
    rig.run(0.3);
    rig.set(plant.estop1, true);
    rig.set(plant.estop2, true);
    rig.run(0.3);
    rig.reset();
    assert!(rig.on());
}

#[test]
fn a_short_between_the_channels_locks_the_relay_out() {
    let plant = plant(None, None);
    let mut rig = Rig::new(&plant);
    rig.set(plant.bridge, true);
    rig.run(0.3);
    rig.reset();
    assert!(!rig.on(), "a cross-circuit blocks the start");
    rig.set(plant.bridge, false);
    rig.run(0.3);
    rig.reset();
    assert!(!rig.on(), "the lock-out holds until both channels open");
    rig.set(plant.estop1, false);
    rig.set(plant.estop2, false);
    rig.run(0.3);
    rig.set(plant.estop1, true);
    rig.set(plant.estop2, true);
    rig.run(0.3);
    rig.reset();
    assert!(rig.on());
}

#[test]
fn an_open_feedback_loop_prevents_the_start() {
    let plant = plant(None, None);
    let mut rig = Rig::new(&plant);
    rig.set(plant.feedback, false);
    rig.run(0.2);
    rig.reset();
    assert!(!rig.on(), "a welded output contactor keeps the loop open");
    rig.set(plant.feedback, true);
    rig.run(0.2);
    rig.reset();
    assert!(rig.on());
}

#[test]
fn losing_the_supply_drops_the_contacts_and_a_return_needs_a_reset() {
    let plant = plant(None, None);
    let mut rig = Rig::new(&plant);
    rig.reset();
    assert!(rig.on());
    rig.set(plant.supply, false);
    rig.run(0.2);
    assert!(!rig.on());
    rig.set(plant.supply, true);
    rig.run(0.5);
    assert!(!rig.on(), "power back does not restart it");
    rig.reset();
    assert!(rig.on());
}

#[test]
fn stop_category_1_contacts_drop_after_the_delay_while_the_instant_ones_drop_at_once() {
    let plant = plant(None, Some(1.0));
    let mut rig = Rig::new(&plant);
    rig.reset();
    assert!(rig.on());
    assert!(rig.lit(plant.lamp_delayed));
    rig.set(plant.estop1, false);
    rig.set(plant.estop2, false);
    rig.run(0.3);
    assert!(!rig.on(), "instant contacts open at once");
    assert!(rig.lit(plant.lamp_delayed), "33-34 still closed");
    rig.run(1.2);
    assert!(!rig.lit(plant.lamp_delayed), "33-34 open after the delay");
}

#[test]
fn without_a_delay_all_contacts_drop_together() {
    let plant = plant(None, None);
    let mut rig = Rig::new(&plant);
    rig.reset();
    assert!(rig.lit(plant.lamp_delayed));
    rig.set(plant.estop1, false);
    rig.set(plant.estop2, false);
    rig.run(0.2);
    assert!(!rig.on());
    assert!(!rig.lit(plant.lamp_delayed));
}

#[test]
fn a_cog_named_on_the_device_replaces_the_built_in() {
    let plant = plant(Some("none"), None);
    let mut rig = Rig::new(&plant);
    rig.run(0.2);
    // The named cog cannot be loaded here; the built-in model is not bound either.
    rig.reset();
    assert!(!rig.on());
}
