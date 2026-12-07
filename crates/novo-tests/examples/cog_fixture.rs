//! Writes the project the Cogs QA scenarios open: a two-channel safety relay `-K1` (built-in
//! symbol) with a two-channel emergency stop `-S1`, a start button `-S2` and two lamps, with the
//! cog `safety-relay-2ch` assigned to `-K1` and carried inside the project.
//!
//! ```text
//! cargo run -p novo-tests --example cog_fixture -- qa/fixtures/cog-safety-relay.novo
//! ```

use novo_core::{
    DeviceTag, Document, Endpoint, Pin, Placement, Point, PotentialKind, Result, SymbolId,
    SymbolRole, Tx, Value,
};
use novo_symbols::Library;

const FILE: &str = "safety-relay-2ch.cog.toml";
const TOML: &str = include_str!("../../novo-app/assets/cogs/safety-relay-2ch.cog.toml");
const ST: &str = include_str!("../../novo-app/assets/cogs/safety-relay-2ch.st");

fn place(
    tx: &mut Tx<'_>,
    library: &Library,
    page: novo_core::PageId,
    key: &str,
    at: (f64, f64),
    role: SymbolRole,
) -> Result<SymbolId> {
    let symbol = library.get(key).unwrap_or_else(|| panic!("no symbol {key}"));
    let pins = symbol
        .connections
        .iter()
        .map(|c| Pin::new(c.id.clone(), c.at[0], c.at[1]))
        .collect();
    let id = tx.place_symbol(page, key, Placement::at(Point::new(at.0, at.1)), pins, role)?;
    let groups: Vec<Vec<u16>> = symbol
        .pass_through()
        .paths()
        .iter()
        .map(|g| g.iter().map(|&i| i as u16).collect())
        .collect();
    if !groups.is_empty() {
        tx.update::<novo_core::SymbolInstance>(id, |s| s.pass_through = groups)?;
    }
    Ok(id)
}

fn pin(tx: &Tx<'_>, symbol: SymbolId, name: &str) -> Endpoint {
    let s = tx.project().symbol(symbol).expect("placed");
    Endpoint::pin(symbol, s.pin_index(name).unwrap_or_else(|| panic!("no pin {name}")))
}

fn build(tx: &mut Tx<'_>) -> Result<()> {
    let library = Library::builtin().expect("library");
    tx.set_info(|i| {
        i.name = "Safety relay cog".into();
        i.properties.insert(format!("cog:{FILE}"), Value::Text(TOML.into()));
        i.properties.insert(format!("cog:{FILE}:st"), Value::Text(ST.into()));
    })?;
    let page = tx.add_page("Safety relay")?;
    let v24 = tx.add_potential("24V", PotentialKind::DcPositive)?;
    let v0 = tx.add_potential("0V", PotentialKind::DcNegative)?;
    let dev = |tx: &mut Tx<'_>, tag: &str, d: &str| {
        let id = tx.add_device(DeviceTag::parse(tag).expect("tag"), d)?;
        Ok::<_, novo_core::ModelError>(SymbolRole::Device { device: id, main: true })
    };
    let k1_role = dev(tx, "-K1", "Safety relay")?;
    let SymbolRole::Device { device: k1, .. } = k1_role else {
        unreachable!()
    };
    tx.set_property(k1, "sim.cog", Some(Value::Text(FILE.into())))?;
    let k1s = place(tx, &library, page, "iec/safety/relay", (100.0, 80.0), k1_role)?;
    let s1_role = dev(tx, "-S1", "Emergency stop")?;
    let s1 = place(tx, &library, page, "iec/safety/emergency_stop_2ch", (130.0, 30.0), s1_role)?;
    let s2_role = dev(tx, "-S2", "Start")?;
    let s2 = place(tx, &library, page, "iec/operators/pushbutton_no", (60.0, 30.0), s2_role)?;
    let h1_role = dev(tx, "-H1", "Safety circuit on")?;
    let h1 = place(tx, &library, page, "iec/signalling/lamp_green", (130.0, 130.0), h1_role)?;
    let h2_role = dev(tx, "-H2", "Safety circuit off")?;
    let h2 = place(tx, &library, page, "iec/signalling/lamp_red", (170.0, 130.0), h2_role)?;
    let feed = |tx: &mut Tx<'_>, p, x, y| {
        place(
            tx,
            &library,
            page,
            "iec/connectivity/potential_feed",
            (x, y),
            SymbolRole::PotentialFeed { potential: p },
        )
    };
    let f24 = feed(tx, v24, 20.0, 10.0)?;
    let f0 = feed(tx, v0, 20.0, 150.0)?;
    let p24 = Endpoint::pin(f24, 0);
    let p0 = Endpoint::pin(f0, 0);
    // Supply and the start button.
    tx.connect(p24, pin(tx, k1s, "A1"))?;
    tx.connect(p0, pin(tx, k1s, "A2"))?;
    tx.connect(p24, pin(tx, s2, "13"))?;
    tx.connect(pin(tx, s2, "14"), pin(tx, k1s, "S34"))?;
    // The two channels through the emergency stop.
    tx.connect(pin(tx, k1s, "S11"), pin(tx, s1, "11"))?;
    tx.connect(pin(tx, s1, "12"), pin(tx, k1s, "S12"))?;
    tx.connect(pin(tx, k1s, "S21"), pin(tx, s1, "21"))?;
    tx.connect(pin(tx, s1, "22"), pin(tx, k1s, "S22"))?;
    // The safety contact 13-14 feeds the green lamp, the monitoring contact 41-42 the red one.
    tx.connect(p24, pin(tx, k1s, "13"))?;
    tx.connect(pin(tx, k1s, "14"), pin(tx, h1, "X1"))?;
    tx.connect(p24, pin(tx, k1s, "41"))?;
    tx.connect(pin(tx, k1s, "42"), pin(tx, h2, "X1"))?;
    tx.connect(pin(tx, h1, "X2"), p0)?;
    tx.connect(pin(tx, h2, "X2"), p0)?;
    Ok(())
}

fn main() {
    let out = std::env::args().nth(1).expect("usage: cog_fixture FILE");
    let mut doc = Document::default();
    doc.transact("Safety relay cog", build).expect("build");
    let _ = std::fs::remove_file(&out);
    novo_storage::ProjectFile::create(std::path::Path::new(&out), doc.project()).expect("save");
    eprintln!("wrote {out}");
}
