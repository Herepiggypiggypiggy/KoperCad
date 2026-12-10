//! Writes the project the safety-link QA scenarios open: safety relay `-K1` with relay data
//! (`dc_input_percent`, `max_fuse_a`), a two-channel e-stop `-S1`, two contactors `-K2`, `-K3`
//! behind outputs 13 and 23, their break contacts in the reset path, and a 10 A fuse `-F1` on
//! the safety contacts.
//!
//! ```text
//! cargo run -p novo-tests --example safety_link_fixture -- qa/fixtures/safety-link-relay-data.novo
//! ```

use novo_core::{
    DeviceTag, Document, Endpoint, Pin, Placement, Point, Result, SymbolId, SymbolRole, Tx, Value,
};
use novo_symbols::Library;

fn place(
    tx: &mut Tx<'_>,
    library: &Library,
    page: novo_core::PageId,
    key: &str,
    at: (f64, f64),
    tag: &str,
) -> Result<(SymbolId, novo_core::DeviceId)> {
    let existing = tx
        .project()
        .devices()
        .find(|d| d.tag.to_string() == tag)
        .map(|d| d.id);
    let device = match existing {
        Some(d) => d,
        None => tx.add_device(DeviceTag::parse(tag).expect("tag"), "")?,
    };
    let symbol = library
        .get(key)
        .unwrap_or_else(|| panic!("no symbol {key}"));
    let pins = symbol
        .connections
        .iter()
        .map(|c| Pin::new(c.id.clone(), c.at[0], c.at[1]))
        .collect();
    let id = tx.place_symbol(
        page,
        key,
        Placement::at(Point::new(at.0, at.1)),
        pins,
        SymbolRole::Device { device, main: true },
    )?;
    Ok((id, device))
}

fn pin(tx: &Tx<'_>, symbol: SymbolId, name: &str) -> Endpoint {
    let s = tx.project().symbol(symbol).expect("placed");
    Endpoint::pin(
        symbol,
        s.pin_index(name).unwrap_or_else(|| panic!("no pin {name}")),
    )
}

fn build(tx: &mut Tx<'_>) -> Result<()> {
    let lib = Library::builtin().expect("library");
    tx.set_info(|i| i.name = "Safety link relay data".into())?;
    let page = tx.add_page("Safety")?;
    let (k1, k1d) = place(tx, &lib, page, "iec/safety/relay", (100.0, 80.0), "-K1")?;
    tx.set_property(k1d, "dc_input_percent", Some(Value::Float(99.0)))?;
    tx.set_property(k1d, "max_fuse_a", Some(Value::Float(6.0)))?;
    let (s1, _) = place(
        tx,
        &lib,
        page,
        "iec/safety/emergency_stop_2ch",
        (130.0, 30.0),
        "-S1",
    )?;
    tx.connect(pin(tx, k1, "S11"), pin(tx, s1, "11"))?;
    tx.connect(pin(tx, s1, "12"), pin(tx, k1, "S12"))?;
    tx.connect(pin(tx, k1, "S21"), pin(tx, s1, "21"))?;
    tx.connect(pin(tx, s1, "22"), pin(tx, k1, "S22"))?;
    let (f1, f1d) = place(tx, &lib, page, "iec/protection/fuse", (60.0, 130.0), "-F1")?;
    tx.set_property(f1d, "rated_current_a", Some(Value::Float(10.0)))?;
    tx.connect(pin(tx, k1, "13"), pin(tx, f1, "1"))?;
    let (c2, _) = place(tx, &lib, page, "iec/coils/contactor", (130.0, 150.0), "-K2")?;
    let (c3, _) = place(tx, &lib, page, "iec/coils/contactor", (170.0, 150.0), "-K3")?;
    tx.connect(pin(tx, f1, "2"), pin(tx, c2, "A1"))?;
    tx.connect(pin(tx, k1, "23"), pin(tx, c3, "A1"))?;
    let (n2, _) = place(tx, &lib, page, "iec/contacts/nc", (100.0, 30.0), "-K2")?;
    let (n3, _) = place(tx, &lib, page, "iec/contacts/nc", (80.0, 30.0), "-K3")?;
    tx.connect(pin(tx, k1, "S34"), pin(tx, n2, "21"))?;
    tx.connect(pin(tx, n2, "22"), pin(tx, n3, "21"))?;
    Ok(())
}

/// Fail-safe PLC variant: F-DI `-A1` (two input symbols, one e-stop each), F-DO `-A2` behind two
/// contactors, their break contacts read back by the standard input `-A3`.
fn build_plc(tx: &mut Tx<'_>) -> Result<()> {
    let lib = Library::builtin().expect("library");
    tx.set_info(|i| i.name = "Safety link fail-safe PLC".into())?;
    let page = tx.add_page("Safety PLC")?;
    let (di1, f) = place(tx, &lib, page, "iec/plc/digital_input", (40.0, 30.0), "-A1")?;
    let (di2, _) = place(tx, &lib, page, "iec/plc/digital_input", (60.0, 30.0), "-A1")?;
    tx.set_property(f, "failsafe", Some(Value::Bool(true)))?;
    let (s1, _) = place(
        tx,
        &lib,
        page,
        "iec/operators/emergency_stop",
        (40.0, 10.0),
        "-S1",
    )?;
    let (s2, _) = place(
        tx,
        &lib,
        page,
        "iec/operators/emergency_stop",
        (60.0, 10.0),
        "-S2",
    )?;
    tx.connect(pin(tx, di1, "1"), Endpoint::pin(s1, 0))?;
    tx.connect(pin(tx, di2, "1"), Endpoint::pin(s2, 0))?;
    let (do1, q) = place(
        tx,
        &lib,
        page,
        "iec/plc/digital_output",
        (100.0, 30.0),
        "-A2",
    )?;
    let (do2, _) = place(
        tx,
        &lib,
        page,
        "iec/plc/digital_output",
        (120.0, 30.0),
        "-A2",
    )?;
    tx.set_property(q, "failsafe", Some(Value::Bool(true)))?;
    let (c1, _) = place(tx, &lib, page, "iec/coils/contactor", (100.0, 80.0), "-K2")?;
    let (c2, _) = place(tx, &lib, page, "iec/coils/contactor", (120.0, 80.0), "-K3")?;
    tx.connect(pin(tx, do1, "1"), pin(tx, c1, "A1"))?;
    tx.connect(pin(tx, do2, "1"), pin(tx, c2, "A1"))?;
    let (r, _) = place(
        tx,
        &lib,
        page,
        "iec/plc/digital_input",
        (160.0, 30.0),
        "-A3",
    )?;
    let (n1, _) = place(tx, &lib, page, "iec/contacts/nc", (160.0, 80.0), "-K2")?;
    let (n2, _) = place(tx, &lib, page, "iec/contacts/nc", (180.0, 80.0), "-K3")?;
    tx.connect(pin(tx, r, "1"), pin(tx, n1, "21"))?;
    tx.connect(pin(tx, n1, "22"), pin(tx, n2, "21"))?;
    Ok(())
}

fn main() {
    let out = std::env::args()
        .nth(1)
        .expect("usage: safety_link_fixture FILE");
    let plc = std::env::args().nth(2).as_deref() == Some("plc");
    let mut doc = Document::default();
    if plc {
        doc.transact("Safety link fail-safe PLC", build_plc)
            .expect("build");
    } else {
        doc.transact("Safety link relay data", build)
            .expect("build");
    }
    let _ = std::fs::remove_file(&out);
    novo_storage::ProjectFile::create(std::path::Path::new(&out), doc.project()).expect("save");
    eprintln!("wrote {out}");
}
