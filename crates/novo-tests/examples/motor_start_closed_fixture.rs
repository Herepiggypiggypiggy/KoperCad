//! Builds the closed-transition QA fixture: the Gate 1 motor starter on a 3 kA supply with the
//! 30 kW, 55 A motor started star-delta with a closed transition (transition resistors) against
//! a load of 1.5 kg m2. The same motor with an open transition is flagged for its changeover
//! spike (fixture motor-start-spike); here Issues stays quiet and Calculations > Motor starters
//! shows the changeover as a closed transition and, with 10 starts per hour stated, the
//! winding temperature of the repeated starts.
//!
//!   cargo run -p novo-tests --example motor_start_closed_fixture -- qa/fixtures
//!
//! Writes `OUT_DIR/motor-start-closed.kopercad`.

use novo_core::Document;
use novo_storage::Session;
use novo_tests::motor_starter;

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&out).unwrap();
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).expect("motor starter");
    doc.transact("Weak supply, star-delta, closed transition", |tx| {
        tx.set_info(|info| {
            info.properties
                .insert("supply.short_circuit_ka".into(), 3.0.into());
        })?;
        tx.set_property(ms.m1, "power_kw", Some(30.0.into()))?;
        tx.set_property(ms.m1, "rated_current_a", Some(55.0.into()))?;
        tx.set_property(ms.m1, "start_method", Some("star-delta".into()))?;
        tx.set_property(ms.m1, "load_inertia_kgm2", Some(1.5.into()))?;
        tx.set_property(ms.m1, "changeover_type", Some("closed".into()))?;
        tx.set_property(ms.m1, "starts_per_hour", Some(10.0.into()))
    })
    .expect("numbers");
    let path = out.join("motor-start-closed.kopercad");
    let _ = std::fs::remove_file(&path);
    Session::create(&path, doc.project()).expect("project file");
    println!("wrote {}", path.display());
}
