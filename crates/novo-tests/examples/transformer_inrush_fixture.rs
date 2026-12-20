//! Builds the magnetising inrush QA fixture: a 1 kVA transformer, 230 V to 230 V, behind a 6 A B
//! breaker -Q1. Its energising inrush (13 times rated, decaying in 0.1 s) is above the magnetic
//! release of the breaker: Issues says it will trip.
//!
//!   cargo run -p novo-tests --example transformer_inrush_fixture -- qa/fixtures
//!
//! Writes `OUT_DIR/transformer-inrush.kopercad`.

use novo_core::{
    DeviceTag, Document, Endpoint, PageId, Placement, Point, PotentialKind, SymbolId, Tx,
};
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

fn feed(
    tx: &mut Tx<'_>,
    page: PageId,
    at: (f64, f64),
    name: &str,
    kind: PotentialKind,
    volts: Option<f64>,
) -> SymbolId {
    let lib = novo_symbols::Library::builtin().unwrap();
    let potential = edit::find_or_add_potential(tx, name, kind, volts).expect("potential");
    let options = PlaceOptions {
        potential: Some(potential),
        ..PlaceOptions::new()
    };
    edit::place(
        tx,
        page,
        lib.get(novo_editor::potential::FEED_SYMBOL).unwrap(),
        Placement::at(Point::new(at.0, at.1)),
        &options,
    )
    .expect("feed")
}

fn target(tx: &Tx<'_>, symbol: SymbolId, pin: &str) -> Target {
    let s = tx.project().symbol(symbol).unwrap();
    let e = Endpoint::pin(symbol, s.pin_index(pin).expect("pin"));
    Target::Endpoint(e, tx.project().endpoint_position(e).unwrap())
}

fn wire(tx: &mut Tx<'_>, page: PageId, a: (SymbolId, &str), b: (SymbolId, &str)) {
    let (from, to) = (target(tx, a.0, a.1), target(tx, b.0, b.1));
    edit::draw_wire(tx, page, from, &[], to).expect("wire");
}

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&out).unwrap();
    let mut doc = Document::default();
    doc.transact("Regulation", |tx| {
        let page = tx.add_page("1")?;
        let live = feed(
            tx,
            page,
            (60.0, 20.0),
            "L",
            PotentialKind::Line,
            Some(230.0),
        );
        let neutral = feed(tx, page, (100.0, 20.0), "N", PotentialKind::Neutral, None);
        let t1 = put(
            tx,
            page,
            "iec/transformers/transformer_1ph_coil",
            (80.0, 80.0),
            "-T1",
        );
        let device = tx.project().symbol(t1).unwrap().device().unwrap();
        tx.set_property(device, "secondary_voltage_v", Some(230.0.into()))?;
        tx.set_property(device, "rated_power_va", Some(1000.0.into()))?;
        tx.set_property(device, "uk_percent", Some(6.0.into()))?;
        tx.set_property(device, "ukr_percent", Some(3.0.into()))?;
        novo_editor::sources::declare_all(tx, &novo_editor::Catalog::builtin())?;
        novo_editor::sources::refresh(tx, &novo_editor::Catalog::builtin())?;
        let q1 = put(tx, page, "iec/protection/mcb_1p", (60.0, 50.0), "-Q1");
        let d = tx.project().symbol(q1).unwrap().device().unwrap();
        tx.set_property(d, "rated_current_a", Some(6.0.into()))?;
        tx.set_property(d, "trip_curve", Some("B".into()))?;
        let lamp = put(tx, page, "iec/signalling/lamp", (60.0, 160.0), "-H1");
        let d = tx.project().symbol(lamp).unwrap().device().unwrap();
        tx.set_property(d, "power_w", Some(100.0.into()))?;
        tx.set_property(d, "voltage_v", Some(230.0.into()))?;
        wire(tx, page, (live, "1"), (q1, "1"));
        wire(tx, page, (q1, "2"), (t1, "1.2"));
        wire(tx, page, (neutral, "1"), (t1, "1.1"));
        wire(tx, page, (t1, "L+"), (lamp, "X1"));
        wire(tx, page, (t1, "L-"), (lamp, "X2"));
        novo_editor::sources::declare_all(tx, &novo_editor::Catalog::builtin())?;
        novo_editor::sources::refresh(tx, &novo_editor::Catalog::builtin())?;
        Ok(())
    })
    .expect("fixture builds");
    let path = out.join("transformer-inrush.kopercad");
    let _ = std::fs::remove_file(&path);
    Session::create(&path, doc.project()).expect("project file");
    println!("wrote {}", path.display());
}
