//! Builds the repeated-starts QA fixture: the Gate 1 motor starter on a stiff 50 kA supply with the
//! 30 kW, 55 A motor started direct against a load of 3 kg m2, 60 times an hour. The supply is
//! no problem; the winding is: Issues names the starts per hour and Calculations > Motor
//! starters shows the permissible rate and the winding temperature.
//!
//!   cargo run -p novo-tests --example motor_start_heating_fixture -- qa/fixtures
//!
//! Writes `OUT_DIR/motor-start-heating.kopercad`.

use novo_core::Document;
use novo_storage::Session;
use novo_tests::motor_starter;

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&out).unwrap();
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).expect("motor starter");
    doc.transact("Stiff supply, 60 starts an hour", |tx| {
        tx.set_info(|info| {
            info.properties
                .insert("supply.short_circuit_ka".into(), 50.0.into());
        })?;
        tx.set_property(ms.m1, "power_kw", Some(30.0.into()))?;
        tx.set_property(ms.m1, "rated_current_a", Some(55.0.into()))?;
        tx.set_property(ms.m1, "load_inertia_kgm2", Some(3.0.into()))?;
        tx.set_property(ms.m1, "starts_per_hour", Some(60.0.into()))
    })
    .expect("numbers");
    let path = out.join("motor-start-heating.kopercad");
    let _ = std::fs::remove_file(&path);
    Session::create(&path, doc.project()).expect("project file");
    println!("wrote {}", path.display());
}
