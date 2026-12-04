//! Builds the supply voltage QA fixture: a 24 V DC power supply -G1 that states no output
//! voltage, wired to a DC load -H1. The supply names its output +24V as the usual control
//! voltage, so the wire list says "+24V (estimate)".
//!
//!   cargo run -p novo-tests --example psu_estimate_fixture -- qa/fixtures
//!
//! Writes `OUT_DIR/psu-estimate.kopercad`.

use novo_core::{DeviceTag, Document, Endpoint, PageId, Placement, Point, SymbolId, Tx};
use novo_editor::edit::{self, PlaceOptions};
use novo_editor::geometry::Target;
use novo_storage::Session;

fn put(tx: &mut Tx<'_>, page: PageId, key: &str, at: (f64, f64), tag: &str) -> SymbolId {
    let lib = novo_symbols::Library::builtin().unwrap();
    let options = PlaceOptions {
        parent: DeviceTag::parse(tag).ok(),
        ..PlaceOptions::new()
    };
    edit::place(
        tx,
        page,
        lib.get(key).expect("library symbol"),
        Placement::at(Point::new(at.0, at.1)),
        &options,
    )
    .expect("place")
}

fn target(tx: &Tx<'_>, symbol: SymbolId, pin: &str) -> Target {
    let s = tx.project().symbol(symbol).unwrap();
    let e = Endpoint::pin(symbol, s.pin_index(pin).expect("pin"));
    Target::Endpoint(e, tx.project().endpoint_position(e).unwrap())
}

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&out).unwrap();
    let mut doc = Document::default();
    doc.transact("Supply voltage", |tx| {
        let page = tx.add_page("1")?;
        let g1 = put(
            tx,
            page,
            "iec/supplies/power_supply_dc",
            (80.0, 60.0),
            "-G1",
        );
        let h1 = put(tx, page, "iec/loads/load_dc", (200.0, 60.0), "-H1");
        for (from, to) in [("L+", "+"), ("M", "-")] {
            let (a, b) = (target(tx, g1, from), target(tx, h1, to));
            edit::draw_wire(tx, page, a, &[], b)?;
        }
        Ok(())
    })
    .expect("fixture builds");
    let path = out.join("psu-estimate.kopercad");
    let _ = std::fs::remove_file(&path);
    Session::create(&path, doc.project()).expect("project file");
    println!("wrote {}", path.display());
}
