//! Writes `qa/fixtures/old-heater-no-pe.novo`: a project saved before the three-phase heater symbol
//! had its PE pin (one heater with three pins, one with the PE pin), for the Issues-line scenario.
//!
//! `cargo run -p novo-tests --example old_heater_fixture -- qa/fixtures/old-heater-no-pe.novo`

use novo_core::{Pin, Placement, Point, Project, SymbolRole};

fn main() {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "old-heater-no-pe.novo".into());
    let mut p = Project::new("Old heater");
    p.transact("setup", |tx| {
        let page = tx.add_page("1")?;
        let three = vec![
            Pin::new("1", 0.0, 0.0),
            Pin::new("2", 8.0, 0.0),
            Pin::new("3", 16.0, 0.0),
        ];
        let mut four = three.clone();
        four.push(Pin::new("PE", 24.0, 8.0));
        for (x, pins) in [(60.0, three), (140.0, four)] {
            tx.place_symbol(
                page,
                "iec/passive/heater_3ph",
                Placement::at(Point::new(x, 60.0)),
                pins,
                SymbolRole::Unassigned,
            )?;
        }
        Ok(())
    })
    .unwrap();
    novo_storage::ProjectFile::create(std::path::Path::new(&out), &p).expect("save");
    println!("wrote {out}");
}
