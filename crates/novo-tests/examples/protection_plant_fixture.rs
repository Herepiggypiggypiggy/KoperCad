//! Writes `qa/fixtures/protection-plant.novo`: a 400 V motor circuit (C16 breaker, switch-disconnector,
//! overload relay set to 8 A class 10, 4 kW motor) and a lamp behind a 30 mA RCD, for the protective
//! device scenarios in the live view.
//!
//! `cargo run -p novo-tests --example protection_plant_fixture -- qa/fixtures/protection-plant.novo`

fn main() {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "protection-plant.novo".into());
    let plant = novo_tests::protection_plant::protection_plant_running();
    novo_storage::ProjectFile::create(std::path::Path::new(&out), plant.doc.project())
        .expect("save");
    println!("wrote {out}");
}
