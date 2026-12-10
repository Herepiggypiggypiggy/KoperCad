//! Builds the pair-voltage QA fixture: the maker-data starter of `pair_data_fixture`, but the tables
//! on the parts were tested at 230 V and the feeder is 400 V, so the Protection window's Map tab says
//! the table is below the circuit voltage (an estimate) and the starter row says the same.
//!
//!   cargo run -p novo-tests --example pair_voltage_fixture -- qa/fixtures
//!
//! Writes `OUT_DIR/pair-voltage.kopercad`.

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
            (ms.f2, "selectivity_pairs", text("FUSE-25=T@230V")),
            (ms.k1, "type_designation", text("CONTACTOR-9")),
            (ms.k1, "coordination_pairs", text("FUSE-25=1@50@230V")),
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
    let path = out.join("pair-voltage.kopercad");
    let _ = std::fs::remove_file(&path);
    Session::create(&path, doc.project()).expect("project file");
    println!("wrote {}", path.display());
}
