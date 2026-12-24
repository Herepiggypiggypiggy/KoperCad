//! A walkthrough evaluates cogs the way the live view does: a phase monitor and a safety relay
//! gate a lamp, and the script checks what the lamp does.

use novo_core::{
    DeviceTag, Document, Endpoint, Pin, Placement, Point, PotentialKind, SymbolId, SymbolRole, Tx,
    Value,
};
use novo_sim::cog::{COG_KEY, st_key, toml_key};
use novo_sim::inject::Defect;
use novo_sim::machine::Machinery;
use novo_sim::walkthrough::{Action, Check, Walkthrough, run, run_with_machinery};

const PHASE_TOML: &str = include_str!("../cog_data/phase-monitor-relay.cog.toml");
const PHASE_ST: &str = include_str!("../cog_data/phase-monitor-relay.st");
const SAFETY_TOML: &str = include_str!("../cog_data/safety-relay-2ch.cog.toml");
const SAFETY_ST: &str = include_str!("../cog_data/safety-relay-2ch.st");

fn put(
    tx: &mut Tx<'_>,
    page: novo_core::PageId,
    key: &str,
    pins: Vec<Pin>,
    role: SymbolRole,
    through: Vec<Vec<u16>>,
) -> SymbolId {
    let id = tx
        .place_symbol(page, key, Placement::at(Point::new(0.0, 0.0)), pins, role)
        .unwrap();
    if !through.is_empty() {
        tx.update::<novo_core::SymbolInstance>(id, |s| s.pass_through = through)
            .unwrap();
    }
    id
}

fn two_pins() -> Vec<Pin> {
    vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)]
}

fn named(names: &[&str]) -> Vec<Pin> {
    names
        .iter()
        .enumerate()
        .map(|(i, n)| Pin::new(*n, 0.0, i as f64 * 8.0))
        .collect()
}

fn dev(d: novo_core::DeviceId) -> SymbolRole {
    SymbolRole::Device {
        device: d,
        main: true,
    }
}

fn embed(tx: &mut Tx<'_>, file: &str, toml: &str, st: &str) {
    tx.set_info(|i| {
        i.properties
            .insert(toml_key(file), Value::Text(toml.into()));
        i.properties.insert(st_key(file), Value::Text(st.into()));
    })
    .unwrap();
}

fn lamp(tx: &mut Tx<'_>, page: novo_core::PageId, tag: &str) -> SymbolId {
    let d = tx.add_device(DeviceTag::product(tag), "").unwrap();
    put(
        tx,
        page,
        "iec/signalling/lamp",
        two_pins(),
        dev(d),
        Vec::new(),
    )
}

fn feed(tx: &mut Tx<'_>, page: novo_core::PageId, p: novo_core::PotentialId) -> Endpoint {
    let f = tx
        .place_symbol(
            page,
            "t/feed",
            Placement::at(Point::new(0.0, 0.0)),
            vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 0.0)],
            SymbolRole::PotentialFeed { potential: p },
        )
        .unwrap();
    Endpoint::pin(f, 1)
}

/// Three phases into a phase monitor (-K1): -H1 on its 15-18 contact, -H2 on 15-16.
fn phase_plant() -> Document {
    let mut doc = Document::default();
    doc.transact("Draw", |tx| {
        let page = tx.add_page("1")?;
        embed(tx, "phase-monitor-relay.cog.toml", PHASE_TOML, PHASE_ST);
        let l = ["L1", "L2", "L3"].map(|n| tx.add_potential(n, PotentialKind::Line).unwrap());
        let n = tx.add_potential("N", PotentialKind::Neutral)?;
        let k = tx.add_device(DeviceTag::product("K1"), "")?;
        tx.set_property(
            k,
            COG_KEY,
            Some(Value::Text("phase-monitor-relay.cog.toml".into())),
        )?;
        let names = ["L1", "L2", "L3", "15", "16", "18"];
        let pin = |s: &str| names.iter().position(|p| *p == s).unwrap() as u16;
        let ks = put(
            tx,
            page,
            "t/phase_monitor",
            named(&names),
            dev(k),
            vec![vec![pin("15"), pin("18")], vec![pin("15"), pin("16")]],
        );
        let kp = |s: &str| Endpoint::pin(ks, pin(s));
        for (i, name) in ["L1", "L2", "L3"].iter().enumerate() {
            let f = feed(tx, page, l[i]);
            tx.connect(f, kp(name))?;
            if i == 0 {
                tx.connect(f, kp("15"))?;
            }
        }
        let fnn = feed(tx, page, n);
        let (h1, h2) = (lamp(tx, page, "H1"), lamp(tx, page, "H2"));
        tx.connect(kp("18"), Endpoint::pin(h1, 0))?;
        tx.connect(kp("16"), Endpoint::pin(h2, 0))?;
        tx.connect(Endpoint::pin(h1, 1), fnn)?;
        tx.connect(Endpoint::pin(h2, 1), fnn)?;
        Ok(())
    })
    .unwrap();
    doc
}

fn expect_lamp(t: f64, device: &str, lit: bool) -> (f64, Action) {
    (
        t,
        Action::Expect {
            check: Check::Lamp {
                device: device.into(),
                lit,
            },
        },
    )
}

fn script(name: &str, steps: Vec<(f64, Action)>) -> Walkthrough {
    steps
        .into_iter()
        .fold(Walkthrough::new(name), |w, (t, a)| w.at(t, a))
}

#[test]
fn a_phase_monitor_closes_after_its_settle_time_and_drops_on_a_lost_phase() {
    let doc = phase_plant();
    let w = script(
        "phase monitor",
        vec![
            expect_lamp(0.2, "-H1", false),
            expect_lamp(0.2, "-H2", true),
            expect_lamp(1.5, "-H1", true),
            expect_lamp(1.5, "-H2", false),
            (
                2.0,
                Action::Inject {
                    with: Defect::PhaseLost {
                        potential: "L3".into(),
                    },
                },
            ),
            expect_lamp(2.1, "-H1", false),
            expect_lamp(2.1, "-H2", true),
        ],
    );
    let report = run(doc.project(), &w);
    assert!(report.ok(), "{}", report.to_markdown());
    assert_eq!(report.passed, 6);
}

#[test]
fn the_same_script_fails_when_the_cog_is_missing() {
    // Without the embedded copy the device stays at rest: the monitor never closes 15-18.
    let mut doc = phase_plant();
    doc.transact("Remove copy", |tx| {
        tx.set_info(|i| {
            i.properties
                .remove(&toml_key("phase-monitor-relay.cog.toml"));
            i.properties.remove(&st_key("phase-monitor-relay.cog.toml"));
        })
    })
    .unwrap();
    let w = script("no cog", vec![expect_lamp(1.5, "-H1", true)]);
    let report = run(doc.project(), &w);
    assert!(!report.ok(), "{}", report.to_markdown());
}

#[test]
fn a_walkthrough_with_a_lookup_finds_cogs_the_project_does_not_carry() {
    let mut doc = phase_plant();
    doc.transact("Remove copy", |tx| {
        tx.set_info(|i| {
            i.properties
                .remove(&toml_key("phase-monitor-relay.cog.toml"));
            i.properties.remove(&st_key("phase-monitor-relay.cog.toml"));
        })
    })
    .unwrap();
    let lookup = |file: &str| {
        novo_sim::cog::Cog::from_texts(file, PHASE_TOML, PHASE_ST).map_err(|e| e.to_string())
    };
    let w = script("lookup", vec![expect_lamp(1.5, "-H1", true)]);
    let report = run_with_machinery(
        doc.project(),
        &w,
        &Machinery {
            cogs: Some(&lookup),
            ..Machinery::default()
        },
    );
    assert!(report.ok(), "{}", report.to_markdown());
}

/// An E-stop chain into a safety relay (-K2): -H1 on 13-14, -H2 on 41-42.
fn safety_plant() -> Document {
    let mut doc = Document::default();
    doc.transact("Draw", |tx| {
        let page = tx.add_page("1")?;
        embed(tx, "safety-relay-2ch.cog.toml", SAFETY_TOML, SAFETY_ST);
        let v24 = tx.add_potential("24V", PotentialKind::DcPositive)?;
        let v0 = tx.add_potential("0V", PotentialKind::DcNegative)?;
        let k = tx.add_device(DeviceTag::product("K2"), "")?;
        tx.set_property(
            k,
            COG_KEY,
            Some(Value::Text("safety-relay-2ch.cog.toml".into())),
        )?;
        let names = [
            "A1", "A2", "S11", "S12", "S21", "S22", "S34", "13", "14", "23", "24", "33", "34",
            "41", "42",
        ];
        let pin = |s: &str| names.iter().position(|p| *p == s).unwrap() as u16;
        let groups = [("13", "14"), ("23", "24"), ("33", "34"), ("41", "42")]
            .iter()
            .map(|(a, b)| vec![pin(a), pin(b)])
            .collect();
        let ks = put(tx, page, "t/safety_relay", named(&names), dev(k), groups);
        let kp = |s: &str| Endpoint::pin(ks, pin(s));
        let (f24, f0) = (feed(tx, page, v24), feed(tx, page, v0));
        for n in ["A1", "13", "41"] {
            tx.connect(f24, kp(n))?;
        }
        tx.connect(f0, kp("A2"))?;
        let mut button = |tag: &str, key: &str| {
            let d = tx.add_device(DeviceTag::product(tag), "").unwrap();
            put(tx, page, key, two_pins(), dev(d), vec![vec![0, 1]])
        };
        let e1 = button("S1", "iec/operators/pushbutton_nc");
        let e2 = button("S2", "iec/operators/pushbutton_nc");
        let st = button("S3", "iec/operators/pushbutton_no");
        tx.connect(kp("S11"), Endpoint::pin(e1, 0))?;
        tx.connect(Endpoint::pin(e1, 1), kp("S12"))?;
        tx.connect(kp("S21"), Endpoint::pin(e2, 0))?;
        tx.connect(Endpoint::pin(e2, 1), kp("S22"))?;
        tx.connect(f24, Endpoint::pin(st, 0))?;
        tx.connect(Endpoint::pin(st, 1), kp("S34"))?;
        let (h1, h2) = (lamp(tx, page, "H1"), lamp(tx, page, "H2"));
        tx.connect(kp("14"), Endpoint::pin(h1, 0))?;
        tx.connect(kp("42"), Endpoint::pin(h2, 0))?;
        for l in [h1, h2] {
            tx.connect(Endpoint::pin(l, 1), f0)?;
        }
        // S11 and S21 are fed from the 24 V rail by the relay's own test pulse in real life;
        // the sample model reads the loops, so the rail feeds them here.
        tx.connect(f24, kp("S11"))?;
        tx.connect(f24, kp("S21"))?;
        Ok(())
    })
    .unwrap();
    doc
}

fn operate(t: f64, device: &str, operated: bool) -> (f64, Action) {
    (
        t,
        Action::Operate {
            device: device.into(),
            pin: None,
            operated,
        },
    )
}

#[test]
fn a_safety_relay_needs_a_start_and_an_estop_drops_it() {
    let doc = safety_plant();
    let w = script(
        "safety relay",
        vec![
            expect_lamp(0.5, "-H1", false),
            expect_lamp(0.5, "-H2", true),
            operate(1.0, "-S3", true),
            expect_lamp(1.3, "-H1", true),
            expect_lamp(1.3, "-H2", false),
            operate(1.5, "-S3", false),
            expect_lamp(1.8, "-H1", true),
            operate(2.0, "-S1", true),
            expect_lamp(2.3, "-H1", false),
            expect_lamp(2.3, "-H2", true),
            operate(2.5, "-S1", false),
            expect_lamp(2.8, "-H1", false),
        ],
    );
    let report = run(doc.project(), &w);
    assert!(report.ok(), "{}", report.to_markdown());
    assert_eq!(report.passed, 8);
}
