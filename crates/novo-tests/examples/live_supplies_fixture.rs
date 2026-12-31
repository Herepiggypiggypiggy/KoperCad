//! Writes the QA fixture for the Live card's supply lines: a soft starter with a 20 s ramp in
//! front of a motor, and a 24 V supply rated 0.5 A that feeds a 48 W lamp.
//!
//!   cargo run -p novo-tests --example live_supplies_fixture -- qa/fixtures
//!
//! Writes `OUT_DIR/live-supplies.novo`.

use novo_core::{
    DeviceTag, Document, Endpoint, PageId, Pin, Placement, Point, PotentialKind, PotentialSpec,
    SymbolId, SymbolRole, Tx, Value,
};
use novo_storage::Session;

type Pins<'a> = &'a [(&'a str, f64, f64)];

fn device(
    tx: &mut Tx<'_>,
    page: PageId,
    (tag, key): (&str, &str),
    at: (f64, f64),
    pins: Pins<'_>,
    property: Option<(&str, f64)>,
) -> novo_core::Result<SymbolId> {
    let device = tx.add_device(DeviceTag::product(tag), "")?;
    if let Some((name, value)) = property {
        tx.update::<novo_core::Device>(device, |d| {
            d.properties.insert(name.to_owned(), Value::Float(value));
        })?;
    }
    tx.place_symbol(
        page,
        key,
        Placement::at(Point::new(at.0, at.1)),
        pins.iter().map(|&(n, x, y)| Pin::new(n, x, y)).collect(),
        SymbolRole::Device { device, main: true },
    )
}

/// A supply named at `at`, wired down to `to`.
fn supply(
    tx: &mut Tx<'_>,
    page: PageId,
    (name, kind, voltage): (&str, PotentialKind, f64),
    at: (f64, f64),
    to: Endpoint,
) -> novo_core::Result<()> {
    let (potential, _) = tx.ensure_potential(PotentialSpec {
        name: name.into(),
        kind,
        voltage: Some(voltage),
    })?;
    let feed = tx.place_symbol(
        page,
        "iec/connectivity/potential_feed",
        Placement::at(Point::new(at.0, at.1)),
        vec![Pin::new("1", 0.0, 8.0)],
        SymbolRole::PotentialFeed { potential },
    )?;
    tx.connect(Endpoint::pin(feed, 0), to)?;
    Ok(())
}

fn draw(tx: &mut Tx<'_>) -> novo_core::Result<()> {
    let page = tx.add_page("1")?;
    let starter = device(
        tx,
        page,
        ("T1", "iec/drives/soft_starter"),
        (60.0, 80.0),
        &[
            ("1L1", 0.0, 0.0),
            ("3L2", 8.0, 0.0),
            ("5L3", 16.0, 0.0),
            ("2T1", 0.0, 24.0),
            ("4T2", 8.0, 24.0),
            ("6T3", 16.0, 24.0),
        ],
        Some(("ramp_s", 20.0)),
    )?;
    let motor = device(
        tx,
        page,
        ("M1", "iec/motors/motor_3ph"),
        (60.0, 140.0),
        &[("U1", 0.0, 0.0), ("V1", 8.0, 0.0), ("W1", 16.0, 0.0)],
        None,
    )?;
    // Bypassed inside: phases go through once it has ramped.
    tx.update::<novo_core::SymbolInstance>(starter, |s| {
        s.pass_through = vec![vec![0, 3], vec![1, 4], vec![2, 5]];
    })?;
    for (i, name) in ["L1", "L2", "L3"].iter().enumerate() {
        let x = 60.0 + i as f64 * 8.0;
        let pin = i as u16;
        supply(
            tx,
            page,
            (name, PotentialKind::Line, 400.0),
            (x, 40.0),
            Endpoint::pin(starter, pin),
        )?;
        tx.connect(Endpoint::pin(starter, pin + 3), Endpoint::pin(motor, pin))?;
    }
    let psu = device(
        tx,
        page,
        ("G1", "iec/supplies/power_supply_dc"),
        (160.0, 80.0),
        &[("L+", 0.0, 24.0), ("L-", 8.0, 24.0)],
        Some(("output_current_a", 0.5)),
    )?;
    let lamp = device(
        tx,
        page,
        ("H1", "iec/signalling/lamp"),
        (160.0, 140.0),
        &[("X1", 0.0, 0.0), ("X2", 0.0, 16.0)],
        Some(("power_w", 48.0)),
    )?;
    supply(
        tx,
        page,
        ("+24V", PotentialKind::DcPositive, 24.0),
        (148.0, 112.0),
        Endpoint::pin(psu, 0),
    )?;
    supply(
        tx,
        page,
        ("0V", PotentialKind::DcNegative, 0.0),
        (184.0, 112.0),
        Endpoint::pin(psu, 1),
    )?;
    tx.connect(Endpoint::pin(psu, 0), Endpoint::pin(lamp, 0))?;
    tx.connect(Endpoint::pin(psu, 1), Endpoint::pin(lamp, 1))?;
    Ok(())
}

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&out).unwrap();
    let mut doc = Document::default();
    doc.transact("Draw", draw).expect("the fixture drawing");
    let path = out.join("live-supplies.novo");
    let _ = std::fs::remove_file(&path);
    Session::create(&path, doc.project()).expect("project file");
    println!("wrote {}", path.display());
}
