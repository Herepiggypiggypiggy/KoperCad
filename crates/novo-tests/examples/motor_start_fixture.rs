//! Builds the motor start QA fixture: the Gate 1 motor starter with a weak supply (2 kA) and a
//! 30 kW, 55 A motor started direct on line. A direct start of that motor on that supply steps
//! the busbar down about a fifth: Issues and Calculations > Motor starters say so and name a
//! method that passes.
//!
//!   cargo run -p novo-tests --example motor_start_fixture -- qa/fixtures
//!
//! Writes `OUT_DIR/motor-start-weak-supply.kopercad`.

use novo_core::Document;
use novo_storage::Session;
use novo_tests::motor_starter;

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&out).unwrap();
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).expect("motor starter");
    doc.transact("Weak supply, big motor", |tx| {
        tx.set_info(|info| {
            info.properties
                .insert("supply.short_circuit_ka".into(), 2.0.into());
        })?;
        tx.set_property(ms.m1, "power_kw", Some(30.0.into()))?;
        tx.set_property(ms.m1, "rated_current_a", Some(55.0.into()))
    })
    .expect("numbers");
    let path = out.join("motor-start-weak-supply.kopercad");
    let _ = std::fs::remove_file(&path);
    Session::create(&path, doc.project()).expect("project file");
    println!("wrote {}", path.display());
}
