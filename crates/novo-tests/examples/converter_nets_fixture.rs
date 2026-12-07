//! Builds the power converter QA fixture: -T1 a 24 V DC supply that states no output voltage,
//! -T2 a dual-rail supply of plus and minus 15 V, -T3 a centre-tapped transformer that states
//! no secondary voltage and -T4 a transformer of 48 V, each wired to loads.
//!
//!   cargo run -p novo-tests --example converter_nets_fixture -- qa/fixtures
//!
//! Writes `OUT_DIR/converter-nets.kopercad`. With `LONG_TAGS=1` the four sources carry a long
//! full tag (`=PLANTSITE+CONTROLCABINET-T1`) and the file is `converter-nets-long.kopercad`, to see
//! very long net names on a printed wire list.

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

fn device(tx: &Tx<'_>, symbol: SymbolId) -> novo_core::DeviceId {
    tx.project().symbol(symbol).unwrap().device().unwrap()
}

fn wire(tx: &mut Tx<'_>, page: PageId, a: (SymbolId, &str), b: (SymbolId, &str)) {
    let (from, to) = (target(tx, a.0, a.1), target(tx, b.0, b.1));
    edit::draw_wire(tx, page, from, &[], to).expect("wire");
}

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&out).unwrap();
    let long = std::env::var_os("LONG_TAGS").is_some();
    let tag = |n: u32| {
        if long {
            format!("=PLANTSITE+CONTROLCABINET-T{n}")
        } else {
            format!("-T{n}")
        }
    };
    let mut doc = Document::default();
    doc.transact("Power converters", |tx| {
        let page = tx.add_page("1")?;
        let dc = "iec/loads/load_dc";
        let ac = "iec/loads/load_1ph";

        let t1 = put(
            tx,
            page,
            "iec/supplies/power_supply_dc",
            (60.0, 60.0),
            &tag(1),
        );
        let h1 = put(tx, page, dc, (60.0, 120.0), "-H1");
        wire(tx, page, (t1, "L+"), (h1, "+"));
        wire(tx, page, (t1, "L-"), (h1, "-"));

        let t2 = put(
            tx,
            page,
            "iec/supplies/power_supply_dual",
            (160.0, 60.0),
            &tag(2),
        );
        let d = device(tx, t2);
        tx.set_property(d, "output_voltage_v", Some(15.0.into()))?;
        let h2 = put(tx, page, dc, (160.0, 120.0), "-H2");
        let h3 = put(tx, page, dc, (200.0, 120.0), "-H3");
        wire(tx, page, (t2, "L+"), (h2, "+"));
        wire(tx, page, (t2, "M"), (h2, "-"));
        wire(tx, page, (t2, "L-"), (h3, "+"));

        let t3 = put(
            tx,
            page,
            "iec/transformers/transformer_1ph_ct",
            (280.0, 60.0),
            &tag(3),
        );
        let h4 = put(tx, page, ac, (280.0, 120.0), "-H4");
        let h5 = put(tx, page, ac, (320.0, 120.0), "-H5");
        wire(tx, page, (t3, "L+"), (h4, "L"));
        wire(tx, page, (t3, "M"), (h4, "N"));
        wire(tx, page, (t3, "L-"), (h5, "L"));

        let t4 = put(
            tx,
            page,
            "iec/transformers/transformer_1ph",
            (400.0, 60.0),
            &tag(4),
        );
        let d = device(tx, t4);
        tx.set_property(d, "secondary_voltage_v", Some(48.0.into()))?;
        let h6 = put(tx, page, ac, (400.0, 120.0), "-H6");
        wire(tx, page, (t4, "L+"), (h6, "L"));
        wire(tx, page, (t4, "L-"), (h6, "N"));
        Ok(())
    })
    .expect("fixture builds");
    let path = out.join(if long {
        "converter-nets-long.kopercad"
    } else {
        "converter-nets.kopercad"
    });
    let _ = std::fs::remove_file(&path);
    Session::create(&path, doc.project()).expect("project file");
    println!("wrote {}", path.display());
}
