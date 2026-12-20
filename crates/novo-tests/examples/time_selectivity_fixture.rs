//! Builds the time-selectivity QA fixture: the distribution board whose main breaker -Q1 has an
//! electronic trip unit with a short-time delay and a 20 kA withstand, over -Q2 (C16), so the
//! Protection window's Map tab shows a "by time delay" cell.
//!
//!   cargo run -p novo-tests --example time_selectivity_fixture -- qa/fixtures
//!
//! Writes `OUT_DIR/time-selectivity.kopercad`.

use novo_core::{Document, Value};
use novo_storage::Session;
use novo_tests::distribution_board;

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    let mut doc = Document::default();
    let b = distribution_board(&mut doc).expect("the board builds");
    doc.transact("electronic trip unit", |tx| {
        let text = |s: &str| Some(Value::Text(s.into()));
        let num = |x: f64| Some(Value::Float(x));
        for (device, key, value) in [
            (b.q1, "breaking_capacity_ka", num(50.0)),
            (b.q1, "trip_unit", text("electronic")),
            (b.q1, "setting_a", num(63.0)),
            (b.q1, "tr_s", num(12.0)),
            (b.q1, "isd", num(8.0)),
            (b.q1, "tsd_s", num(0.3)),
            (b.q1, "icw_ka", num(20.0)),
            (b.q2, "breaking_capacity_ka", num(25.0)),
            (b.q2, "trip_curve", text("C")),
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
    let path = out.join("time-selectivity.kopercad");
    let _ = std::fs::remove_file(&path);
    Session::create(&path, doc.project()).expect("project file");
    println!("wrote {}", path.display());
}
