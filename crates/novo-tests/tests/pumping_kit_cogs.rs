//! The cogs of the pumping kit (`addons/process-pumping/pack/data/cogs`): each loads with its
//! program, binds pins its symbol has, and works its terminals in a drawn circuit.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use novo_core::{
    DeviceTag, Document, Endpoint, Pin, Placement, Point, PotentialKind, SymbolId, SymbolRole, Tx,
    Value,
};
use novo_sim::cog::{COG_KEY, Cog, CogBench, CogSpec, PARAM_PREFIX};
use novo_sim::{Clock, Faults, PoleState, loads_on};

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../addons/process-pumping/pack/data/cogs")
}

fn cog(name: &str) -> Cog {
    let toml = std::fs::read_to_string(dir().join(format!("{name}.cog.toml"))).unwrap();
    let st = std::fs::read_to_string(dir().join(format!("{name}.st"))).unwrap();
    Cog::from_texts(&format!("{name}.cog.toml"), &toml, &st)
        .unwrap_or_else(|e| panic!("{name}: {e}"))
}

#[test]
fn every_cog_loads_and_names_its_own_program() {
    let mut found: Vec<String> = std::fs::read_dir(dir())
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter_map(|n| n.strip_suffix(".cog.toml").map(str::to_owned))
        .collect();
    found.sort();
    assert_eq!(
        found,
        [
            "cycle-timer",
            "damper-actuator",
            "filter-backwash",
            "level-relay",
            "pump-alternation",
            "valve-actuator"
        ]
    );
    for name in found {
        let toml = std::fs::read_to_string(dir().join(format!("{name}.cog.toml"))).unwrap();
        let spec = CogSpec::parse(&toml).unwrap();
        assert_eq!(spec.program, format!("{name}.st"));
        cog(&name);
    }
}

/// The pins a cog names, in the order of the file.
fn pins_named(name: &str) -> Vec<String> {
    let toml = std::fs::read_to_string(dir().join(format!("{name}.cog.toml"))).unwrap();
    let table: toml::Table = toml.parse().unwrap();
    let mut out: Vec<String> = Vec::new();
    fn walk(v: &toml::Value, out: &mut Vec<String>) {
        match v {
            toml::Value::Array(a) => a.iter().for_each(|v| walk(v, out)),
            toml::Value::Table(t) => t
                .iter()
                .filter(|(k, _)| *k != "params" && *k != "sense" && *k != "action" && *k != "rest")
                .for_each(|(_, v)| walk(v, out)),
            toml::Value::String(s) if !out.contains(s) => out.push(s.clone()),
            _ => {}
        }
    }
    for part in ["inputs", "outputs"] {
        walk(&table["behavior"][part], &mut out);
    }
    out
}

#[test]
fn the_symbols_have_the_pins_the_cogs_name() {
    let library = novo_symbols::Library::builtin().unwrap();
    for (name, symbol) in [
        ("pump-alternation", "iec/controllers/pump_alternation"),
        ("filter-backwash", "iec/controllers/filter_backwash"),
        ("level-relay", "iec/controllers/level_relay"),
        ("valve-actuator", "iec/loads/valve_actuator"),
    ] {
        let def = library.get(symbol).unwrap_or_else(|| panic!("{symbol}"));
        for pin in pins_named(name) {
            assert!(
                def.connections.iter().any(|c| c.id == pin),
                "{symbol} has no pin {pin}"
            );
        }
    }
}

/// A device with one cog, a contact in front of every input and a lamp behind every output.
struct Rig {
    doc: Document,
    bench: CogBench,
    hand: PoleState,
    clock: Clock,
    held: BTreeSet<SymbolId>,
    contacts: BTreeMap<String, SymbolId>,
    lamps: BTreeMap<String, SymbolId>,
    on: Vec<String>,
}

fn part(tx: &mut Tx<'_>, page: novo_core::PageId, tag: Option<&str>, y: f64) -> SymbolId {
    let role = match tag {
        Some(tag) => SymbolRole::Device {
            device: tx.add_device(DeviceTag::product(tag), "").unwrap(),
            main: true,
        },
        None => SymbolRole::Unassigned,
    };
    let pins = vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)];
    tx.place_symbol(
        page,
        if tag.is_some() {
            "t/lamp"
        } else {
            "t/contact/no"
        },
        Placement::at(Point::new(100.0, y)),
        pins,
        role,
    )
    .unwrap()
}

impl Rig {
    /// `common`: the pin on 0 V. `inputs` sit behind a contact on 24 V, or on the named pin.
    /// `outputs` are contacts from a pin (fed with 24 V unless it is an input) to a lamp.
    fn new(
        name: &str,
        params: &[(&str, Value)],
        common: &str,
        inputs: &[(&str, &str)],
        outputs: &[(&str, &str)],
    ) -> Rig {
        let pins = pins_named(name);
        let mut doc = Document::default();
        let (contacts, lamps) = doc
            .transact("Draw", |tx| {
                let page = tx.add_page("1")?;
                let feed = |tx: &mut Tx<'_>, name: &str, kind, y| {
                    let p = tx.add_potential(name, kind).unwrap();
                    let at = Placement::at(Point::new(300.0, y));
                    let pin = vec![Pin::new("1", 0.0, 0.0)];
                    let role = SymbolRole::PotentialFeed { potential: p };
                    let id = tx.place_symbol(page, "t/feed", at, pin, role).unwrap();
                    Endpoint::pin(id, 0)
                };
                let plus = feed(tx, "24V", PotentialKind::DcPositive, 0.0);
                let zero = feed(tx, "0V", PotentialKind::DcNegative, 10.0);
                let device = tx.add_device(DeviceTag::product("K1"), "")?;
                let file = Value::Text(format!("{name}.cog.toml"));
                tx.set_property(device, COG_KEY, Some(file))?;
                for (key, value) in params {
                    tx.set_property(device, format!("{PARAM_PREFIX}{key}"), Some(value.clone()))?;
                }
                let body = tx.place_symbol(
                    page,
                    "t/box",
                    Placement::at(Point::new(0.0, 0.0)),
                    pins.iter()
                        .enumerate()
                        .map(|(i, n)| Pin::new(n, 0.0, i as f64 * 8.0))
                        .collect(),
                    SymbolRole::Device { device, main: true },
                )?;
                let pin = |n: &str| {
                    let at = pins.iter().position(|p| p == n);
                    Endpoint::pin(body, at.unwrap_or_else(|| panic!("no pin {n}")) as u16)
                };
                if !common.is_empty() {
                    tx.connect(zero, pin(common))?;
                }
                let mut contacts = BTreeMap::new();
                for (i, (to, from)) in inputs.iter().enumerate() {
                    let c = part(tx, page, None, 20.0 + 10.0 * i as f64);
                    tx.update::<novo_core::SymbolInstance>(c, |s| {
                        s.pass_through = vec![vec![0, 1]]
                    })?;
                    let source = if *from == "+" { plus } else { pin(from) };
                    tx.connect(source, Endpoint::pin(c, 0))?;
                    tx.connect(Endpoint::pin(c, 1), pin(to))?;
                    contacts.insert((*to).to_owned(), c);
                }
                let mut lamps = BTreeMap::new();
                let mut fed = Vec::new();
                for (i, (from, to)) in outputs.iter().enumerate() {
                    if !inputs.iter().any(|(p, _)| p == from) && !fed.contains(from) {
                        tx.connect(plus, pin(from))?;
                        fed.push(*from);
                    }
                    let lamp = part(tx, page, Some(&format!("H{i}")), 200.0 + 10.0 * i as f64);
                    tx.connect(pin(to), Endpoint::pin(lamp, 0))?;
                    tx.connect(Endpoint::pin(lamp, 1), zero)?;
                    lamps.insert((*to).to_owned(), lamp);
                }
                Ok::<_, novo_core::ModelError>((contacts, lamps))
            })
            .unwrap()
            .0;
        let mut bench = CogBench::new();
        let model = cog(name);
        bench.sync(doc.project(), &|_| Ok(model.clone()));
        let mut rig = Rig {
            doc,
            bench,
            hand: PoleState::all_open(),
            clock: Clock::new(),
            held: BTreeSet::new(),
            contacts,
            lamps,
            on: Vec::new(),
        };
        rig.run(0.2);
        rig
    }

    fn set(&mut self, inputs: &[&str], closed: bool) -> &mut Rig {
        for i in inputs {
            self.hand
                .set_all(self.doc.project(), self.contacts[*i], closed);
        }
        self
    }

    /// Runs on and gives the outputs that are live.
    fn run(&mut self, seconds: f64) -> String {
        let project = self.doc.project();
        let netlist = project.netlist();
        for _ in 0..(seconds / 0.1).round() as usize {
            let s = self.bench.run(
                project,
                &netlist,
                &self.hand,
                &BTreeSet::new(),
                &self.held,
                &mut self.clock,
                &Faults::default(),
                0.1,
            );
            self.held = s.energized.clone();
            let live = loads_on(project, &netlist, &s.solution);
            self.on = self
                .lamps
                .iter()
                .filter(|(_, l)| live.contains(l))
                .map(|(n, _)| n.clone())
                .collect();
        }
        self.on.join(" ")
    }
}

const Q: [(&str, &str); 4] = [("A1", "Q1"), ("A1", "Q2"), ("A1", "Q3"), ("A1", "Q4")];

fn pumps(params: &[(&str, i64)]) -> Rig {
    let params: Vec<(&str, Value)> = params.iter().map(|(k, v)| (*k, Value::Int(*v))).collect();
    let inputs = ["A1", "LD", "LG", "T1", "T2", "T3", "T4"].map(|p| (p, "+"));
    let mut rig = Rig::new("pump-alternation", &params, "A2", &inputs, &Q);
    rig.set(&["A1"], true).run(0.5);
    rig
}

#[test]
fn pumps_take_turns_and_a_standby_steps_in() {
    let mut rig = pumps(&[("pumps", 3), ("duty", 1)]);
    let mut order = Vec::new();
    for _ in 0..4 {
        order.push(rig.set(&["LD"], true).run(1.0));
        assert_eq!(rig.set(&["LD"], false).run(1.0), "");
    }
    assert_eq!(order, ["Q1", "Q2", "Q3", "Q1"]);
    // Pump 2 leads now; it trips and pump 3 takes over at once, and gives it back after the repair.
    assert_eq!(rig.set(&["LD"], true).run(1.0), "Q2");
    assert_eq!(rig.set(&["T2"], true).run(0.5), "Q3");
    assert_eq!(rig.set(&["T1", "T3"], true).run(0.5), "");
    assert_eq!(rig.set(&["T1", "T2", "T3"], false).run(0.5), "Q2");
}

#[test]
fn duty_pumps_start_one_after_the_other() {
    let mut rig = pumps(&[("pumps", 4), ("duty", 3), ("stagger", 2)]);
    assert_eq!(rig.set(&["LD", "LG"], true).run(1.0), "Q1");
    assert_eq!(rig.run(2.0), "Q1 Q2");
    assert_eq!(rig.run(2.0), "Q1 Q2 Q3");
    assert_eq!(rig.run(5.0), "Q1 Q2 Q3", "the standby stays off");
    assert_eq!(rig.set(&["LG"], false).run(0.5), "Q1");
    // No supply, no pumps.
    assert_eq!(rig.set(&["A1"], false).run(0.5), "");
}

#[test]
fn a_long_run_passes_the_lead_on_when_asked() {
    let mut rig = pumps(&[("pumps", 2), ("change_after", 10)]);
    assert_eq!(rig.set(&["LD"], true).run(8.0), "Q1");
    assert_eq!(rig.run(4.0), "Q2");
    assert_eq!(rig.run(10.0), "Q1");
}

#[test]
fn a_level_relay_holds_between_its_electrodes() {
    let build = |fill| {
        Rig::new(
            "level-relay",
            &[("fill", Value::Bool(fill))],
            "A2",
            &[("A1", "+"), ("MX", "C"), ("MN", "C")],
            &[("11", "14"), ("11", "12")],
        )
    };
    let mut pit = build(false);
    assert_eq!(pit.run(1.0), "12");
    assert_eq!(pit.set(&["A1", "MN"], true).run(3.0), "12");
    assert_eq!(pit.set(&["MX"], true).run(0.5), "12", "a wave");
    assert_eq!(pit.run(1.5), "14");
    assert_eq!(pit.set(&["MX"], false).run(5.0), "14", "until it is low");
    assert_eq!(pit.set(&["MN"], false).run(2.0), "12");

    let mut tank = build(true);
    assert_eq!(tank.set(&["A1"], true).run(2.0), "14", "dry: fill it");
    assert_eq!(tank.set(&["MN"], true).run(5.0), "14");
    assert_eq!(tank.set(&["MX"], true).run(2.0), "12");
    assert_eq!(tank.set(&["MX"], false).run(5.0), "12");
}

#[test]
fn a_cycle_timer_pulses_while_its_coil_is_live() {
    let mut rig = Rig::new(
        "cycle-timer",
        &[("on_time", Value::Int(2)), ("off_time", Value::Int(6))],
        "A2",
        &[("A1", "+")],
        &[("15", "18"), ("15", "16")],
    );
    assert_eq!(rig.run(1.0), "16");
    assert_eq!(rig.set(&["A1"], true).run(1.0), "18");
    let on = (0..160).filter(|_| rig.run(0.1) == "18").count() as f64 / 160.0;
    assert!((on - 0.25).abs() < 0.03, "on for a quarter of it: {on}");
    assert_eq!(rig.set(&["A1"], false).run(0.5), "16");
}

#[test]
fn a_valve_turned_round_halfway_needs_half_the_time_back() {
    let mut rig = Rig::new(
        "valve-actuator",
        &[("travel", Value::Int(10))],
        "N",
        &[("OP", "+"), ("CL", "+")],
        &[("O1", "O2"), ("C1", "C2")],
    );
    assert_eq!(rig.run(1.0), "C2");
    assert_eq!(rig.set(&["OP"], true).run(5.0), "");
    assert_eq!(rig.set(&["OP"], false).run(20.0), "", "it stands still");
    rig.set(&["CL"], true);
    assert_eq!(rig.run(4.0), "");
    assert_eq!(rig.run(2.0), "C2");
    assert_eq!(rig.set(&["CL"], false).set(&["OP"], true).run(9.0), "");
    assert_eq!(rig.run(2.0), "O2");
    assert_eq!(rig.set(&["CL"], true).run(20.0), "O2", "both: no movement");
}

#[test]
fn a_damper_closes_on_its_spring_from_where_it_is() {
    let mut rig = Rig::new(
        "damper-actuator",
        &[
            ("open_time", Value::Int(20)),
            ("spring_time", Value::Int(10)),
        ],
        "1",
        &[("2", "+")],
        &[("S1", "S2"), ("S4", "S6")],
    );
    assert_eq!(rig.run(1.0), "S2");
    assert_eq!(rig.set(&["2"], true).run(10.0), "");
    assert_eq!(rig.run(10.0), "S6");
    // Half shut, then live again: half the opening time.
    assert_eq!(rig.set(&["2"], false).run(5.0), "");
    assert_eq!(rig.set(&["2"], true).run(8.0), "");
    assert_eq!(rig.run(2.5), "S6");
    assert_eq!(rig.set(&["2"], false).run(10.0), "S2");
}

#[test]
fn a_filter_washes_and_reports_a_filter_that_stays_dirty() {
    let inputs = ["A1", "EN", "DF", "MB", "UV", "TK", "TP", "RS"].map(|p| (p, "+"));
    let outputs = ["V1", "V2", "V3", "PB", "PD", "LU", "FA"].map(|p| ("A1", p));
    let time = |k, s| (k, Value::Int(s));
    let mut rig = Rig::new(
        "filter-backwash",
        &[
            time("warm_up", 5),
            time("dirty_delay", 2),
            time("settle", 2),
            time("wash", 6),
            time("rinse", 4),
        ],
        "A2",
        &inputs,
        &outputs,
    );
    assert_eq!(rig.set(&["A1", "EN", "TK"], true).run(2.0), "LU");
    assert_eq!(rig.set(&["UV"], true).run(1.0), "LU PD V1");
    assert_eq!(rig.set(&["DF"], true).run(3.0), "LU", "settling");
    assert_eq!(rig.run(3.0), "LU PB V2");
    assert_eq!(rig.set(&["DF"], false).run(6.0), "LU V3");
    assert_eq!(rig.run(4.0), "LU PD V1");
    // Dirty through the whole wash: one more service, with the fault, until the reset.
    rig.set(&["DF"], true).run(18.0);
    assert_eq!(rig.run(3.0), "FA LU PD V1");
    assert_eq!(
        rig.set(&["DF"], false).set(&["RS"], true).run(1.0),
        "LU PD V1"
    );
    // The lamp fails: the water stops.
    assert_eq!(rig.set(&["UV", "RS"], false).run(1.0), "FA LU");
}
