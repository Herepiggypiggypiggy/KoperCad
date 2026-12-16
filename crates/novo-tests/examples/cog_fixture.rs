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
    let symbol = library
        .get(key)
        .unwrap_or_else(|| panic!("no symbol {key}"));
    place_symbol(tx, symbol, page, at, role)
}

fn place_symbol(
    tx: &mut Tx<'_>,
    symbol: &novo_symbols::Symbol,
    page: novo_core::PageId,
    at: (f64, f64),
    role: SymbolRole,
) -> Result<SymbolId> {
    let key = symbol.id.as_str();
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
    Endpoint::pin(
        symbol,
        s.pin_index(name).unwrap_or_else(|| panic!("no pin {name}")),
    )
}

fn build(tx: &mut Tx<'_>) -> Result<()> {
    build_with(tx, false)
}

/// `builtin`: the relay names no cog, so the simulator's built-in safety relay model runs it.
fn build_with(tx: &mut Tx<'_>, builtin: bool) -> Result<()> {
    let library = Library::builtin().expect("library");
    tx.set_info(|i| {
        i.name = "Safety relay cog".into();
        if !builtin {
            i.properties
                .insert(format!("cog:{FILE}"), Value::Text(TOML.into()));
            i.properties
                .insert(format!("cog:{FILE}:st"), Value::Text(ST.into()));
        }
    })?;
    let page = tx.add_page("Safety relay")?;
    let v24 = tx.add_potential("24V", PotentialKind::DcPositive)?;
    let v0 = tx.add_potential("0V", PotentialKind::DcNegative)?;
    let dev = |tx: &mut Tx<'_>, tag: &str, d: &str| {
        let id = tx.add_device(DeviceTag::parse(tag).expect("tag"), d)?;
        Ok::<_, novo_core::ModelError>(SymbolRole::Device {
            device: id,
            main: true,
        })
    };
    let k1_role = dev(tx, "-K1", "Safety relay")?;
    let SymbolRole::Device { device: k1, .. } = k1_role else {
        unreachable!()
    };
    if !builtin {
        tx.set_property(k1, "sim.cog", Some(Value::Text(FILE.into())))?;
    }
    let k1s = place(
        tx,
        &library,
        page,
        "iec/safety/relay",
        (100.0, 80.0),
        k1_role,
    )?;
    let s1_role = dev(tx, "-S1", "Emergency stop")?;
    let s1 = place(
        tx,
        &library,
        page,
        "iec/safety/emergency_stop_2ch",
        (130.0, 30.0),
        s1_role,
    )?;
    let s2_role = dev(tx, "-S2", "Start")?;
    let s2 = place(
        tx,
        &library,
        page,
        "iec/operators/pushbutton_no",
        (60.0, 30.0),
        s2_role,
    )?;
    let h1_role = dev(tx, "-H1", "Safety circuit on")?;
    let h1 = place(
        tx,
        &library,
        page,
        "iec/signalling/lamp_green",
        (130.0, 130.0),
        h1_role,
    )?;
    let h2_role = dev(tx, "-H2", "Safety circuit off")?;
    let h2 = place(
        tx,
        &library,
        page,
        "iec/signalling/lamp_red",
        (170.0, 130.0),
        h2_role,
    )?;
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

const PNOZ_FILE: &str = "pnoz-x3p.cog.toml";
const PNOZ_TOML: &str = include_str!("../../novo-app/assets/cogs/pnoz-x3p.cog.toml");
const PNOZ_ST: &str = include_str!("../../novo-app/assets/cogs/pnoz-x3p.st");

/// A PNOZ X3P-like device made with the custom device creator (every terminal of the user's
/// model), wired to a supply, two E-stop channels, a jumpered channel, a start loop and lamps,
/// with the cog `pnoz-x3p` assigned and carried in the project.
fn build_pnoz(tx: &mut Tx<'_>) -> Result<()> {
    use novo_parts::custom_device::{self as cd, DeviceSpec, Kind, PinKind, PinSpec, Side};
    let library = Library::builtin().expect("library");
    let mut spec = DeviceSpec::new("PNOZ X3P");
    spec.kind = Kind::Device;
    spec.glyph = "PNOZ".into();
    spec.pins.clear();
    for n in [
        "A1", "S11", "S12", "S21", "S22", "S31", "S32", "S33", "S34", "Y30", "Y31",
    ] {
        spec.pins.push(PinSpec::new(n, Side::Top, PinKind::Signal));
    }
    for n in ["A2", "13", "14", "23", "24", "33", "34", "41", "42", "Y32"] {
        spec.pins
            .push(PinSpec::new(n, Side::Bottom, PinKind::Signal));
    }
    let symbol = spec.symbol().unwrap_or_else(|e| panic!("{e:?}"));
    tx.set_info(|i| {
        i.name = "PNOZ X3P cog".into();
        i.properties
            .insert(cd::project_key(&spec.slug()), Value::Text(spec.to_toml()));
        i.properties
            .insert(format!("cog:{PNOZ_FILE}"), Value::Text(PNOZ_TOML.into()));
        i.properties
            .insert(format!("cog:{PNOZ_FILE}:st"), Value::Text(PNOZ_ST.into()));
    })?;
    let page = tx.add_page("PNOZ X3P")?;
    let v24 = tx.add_potential("24V", PotentialKind::DcPositive)?;
    let v0 = tx.add_potential("0V", PotentialKind::DcNegative)?;
    let dev = |tx: &mut Tx<'_>, tag: &str, d: &str| {
        let id = tx.add_device(DeviceTag::parse(tag).expect("tag"), d)?;
        Ok::<_, novo_core::ModelError>((
            id,
            SymbolRole::Device {
                device: id,
                main: true,
            },
        ))
    };
    let (k1, k1_role) = dev(tx, "-K1", "PNOZ X3P")?;
    tx.set_property(k1, "sim.cog", Some(Value::Text(PNOZ_FILE.into())))?;
    let k = place_symbol(tx, &symbol, page, (100.0, 90.0), k1_role)?;
    let place_lib = |tx: &mut Tx<'_>, key: &str, tag: &str, d: &str, at| -> Result<SymbolId> {
        let (_, role) = dev(tx, tag, d)?;
        place(tx, &library, page, key, at, role)
    };
    let s1 = place_lib(
        tx,
        "iec/safety/emergency_stop_2ch",
        "-S1",
        "Emergency stop",
        (60.0, 30.0),
    )?;
    let s2 = place_lib(
        tx,
        "iec/operators/pushbutton_no",
        "-S2",
        "Start",
        (200.0, 30.0),
    )?;
    let h1 = place_lib(
        tx,
        "iec/signalling/lamp_green",
        "-H1",
        "Safety circuit on",
        (110.0, 150.0),
    )?;
    let h2 = place_lib(
        tx,
        "iec/signalling/lamp_red",
        "-H2",
        "Monitoring",
        (150.0, 150.0),
    )?;
    let h3 = place_lib(
        tx,
        "iec/signalling/lamp_white",
        "-H3",
        "Status output Y32",
        (190.0, 150.0),
    )?;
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
    let f0 = feed(tx, v0, 20.0, 190.0)?;
    let (p24, p0) = (Endpoint::pin(f24, 0), Endpoint::pin(f0, 0));
    for n in ["A1", "Y31"] {
        tx.connect(p24, pin(tx, k, n))?;
    }
    tx.connect(p0, pin(tx, k, "A2"))?;
    // Y30 is the status supply's reference.
    tx.connect(p0, pin(tx, k, "Y30"))?;
    tx.connect(pin(tx, k, "S11"), pin(tx, s1, "11"))?;
    tx.connect(pin(tx, s1, "12"), pin(tx, k, "S12"))?;
    tx.connect(pin(tx, k, "S21"), pin(tx, s1, "21"))?;
    tx.connect(pin(tx, s1, "22"), pin(tx, k, "S22"))?;
    tx.connect(pin(tx, k, "S31"), pin(tx, k, "S32"))?;
    tx.connect(pin(tx, k, "S33"), pin(tx, s2, "13"))?;
    tx.connect(pin(tx, s2, "14"), pin(tx, k, "S34"))?;
    tx.connect(p24, pin(tx, k, "13"))?;
    tx.connect(pin(tx, k, "14"), pin(tx, h1, "X1"))?;
    tx.connect(p24, pin(tx, k, "41"))?;
    tx.connect(pin(tx, k, "42"), pin(tx, h2, "X1"))?;
    tx.connect(pin(tx, k, "Y32"), pin(tx, h3, "X1"))?;
    for h in [h1, h2, h3] {
        tx.connect(pin(tx, h, "X2"), p0)?;
    }
    Ok(())
}

fn main() {
    let out = std::env::args()
        .nth(1)
        .expect("usage: cog_fixture FILE [pnoz|builtin]");
    let mode = std::env::args().nth(2);
    let pnoz = mode.as_deref() == Some("pnoz");
    let builtin = mode.as_deref() == Some("builtin");
    let mut doc = Document::default();
    if pnoz {
        doc.transact("PNOZ X3P cog", build_pnoz).expect("build");
    } else {
        doc.transact("Safety relay cog", |tx| build_with(tx, builtin))
            .expect("build");
    }
    let _ = std::fs::remove_file(&out);
    novo_storage::ProjectFile::create(std::path::Path::new(&out), doc.project()).expect("save");
    eprintln!("wrote {out}");
}
