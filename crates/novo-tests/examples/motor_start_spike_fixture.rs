//! Builds the star-delta spike QA fixture: the Gate 1 motor starter on a 3 kA supply with the
//! 30 kW, 55 A motor started star-delta against a load of 1.5 kg m2. The star step is gentle,
//! but closing the delta against the residual rotor voltage pulls the busbar down more than a
//! direct start: Issues names the changeover spike and Calculations > Motor starters shows
//! the start time, the rotor heat and the spike.
//!
//!   cargo run -p novo-tests --example motor_start_spike_fixture -- qa/fixtures
//!
//! Writes `OUT_DIR/motor-start-spike.kopercad`.

use novo_core::Document;
use novo_storage::Session;
use novo_tests::motor_starter;

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&out).unwrap();
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).expect("motor starter");
    doc.transact("Weak supply, star-delta", |tx| {
        tx.set_info(|info| {
            info.properties
                .insert("supply.short_circuit_ka".into(), 3.0.into());
        })?;
        tx.set_property(ms.m1, "power_kw", Some(30.0.into()))?;
        tx.set_property(ms.m1, "rated_current_a", Some(55.0.into()))?;
        tx.set_property(ms.m1, "start_method", Some("star-delta".into()))?;
        tx.set_property(ms.m1, "load_inertia_kgm2", Some(1.5.into()))
    })
    .expect("numbers");
    let path = out.join("motor-start-spike.kopercad");
    let _ = std::fs::remove_file(&path);
    Session::create(&path, doc.project()).expect("project file");
    println!("wrote {}", path.display());
}
