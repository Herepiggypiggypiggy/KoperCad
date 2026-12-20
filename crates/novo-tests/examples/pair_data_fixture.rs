//! Builds the maker pair-data QA fixture: the Gate 1 motor starter with a fuse, a contactor and an
//! overload relay that carry a maker's table on their parts: the fuse as upstream type, the relay
//! with a total selectivity and a back-up limit, and the contactor coordinated with that fuse to
//! type 1 only (the project asks for type 2), so the Protection window's Map tab shows a
//! maker-table cell and Issues shows "Starter coordination".
//!
//!   cargo run -p novo-tests --example pair_data_fixture -- qa/fixtures
//!
//! Writes `OUT_DIR/pair-data.kopercad`.

use novo_core::{Document, Value};
use novo_storage::Session;
use novo_tests::motor_starter;

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).expect("the starter builds");
    doc.transact("maker pair data", |tx| {
        let text = |s: &str| Some(Value::Text(s.into()));
        for (device, key, value) in [
            (ms.f1, "rated_current_a", Some(Value::Float(25.0))),
            (ms.f1, "breaking_capacity_ka", Some(Value::Float(100.0))),
            (ms.f1, "type_designation", text("FUSE-25")),
            (ms.f2, "rated_current_a", Some(Value::Float(6.3))),
            (ms.f2, "setting_a", Some(Value::Float(5.0))),
            (ms.f2, "trip_class", text("10")),
            (ms.f2, "type_designation", text("RELAY-6")),
            (ms.f2, "selectivity_pairs", text("FUSE-25=T")),
            (ms.k1, "type_designation", text("CONTACTOR-9")),
            (ms.k1, "coordination_pairs", text("FUSE-25=1@50")),
        ] {
            tx.set_property(device, key, value)?;
        }
        tx.set_info(|i| {
            i.properties
                .insert("supply.short_circuit_ka".into(), Value::Float(10.0));
        })?;
        Ok(())
    })
    .expect("fixture builds");
    let path = out.join("pair-data.kopercad");
    let _ = std::fs::remove_file(&path);
    Session::create(&path, doc.project()).expect("project file");
    println!("wrote {}", path.display());
}
