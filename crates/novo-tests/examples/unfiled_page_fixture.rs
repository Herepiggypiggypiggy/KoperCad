//! Writes the QA fixture with one unfiled page: "Motor start" has no group or cabinet, but its
//! contactor `=A1+CAB-K1` carries a function and a location, so the Navigator offers the
//! "pages in no group" banner (File them / Not now). The banner shows only in a project that
//! already has a group or cabinet, so a spare cabinet `+PNL` is there too.
//!
//! ```text
//! cargo run -p novo-tests --example unfiled_page_fixture -- qa/fixtures/unfiled-page.novo
//! ```

use novo_core::{DeviceTag, Document, Pin, Placement, Point, SymbolRole};
use novo_storage::Session;
use novo_symbols::Library;

fn main() {
    let path = std::path::PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "unfiled-page.novo".into()),
    );
    let library = Library::builtin().expect("library");
    let mut doc = Document::default();
    doc.transact("Unfiled page", |tx| {
        tx.set_info(|i| i.name = "Unfiled page".into())?;
        // The banner only shows in a project that already has groups or cabinets.
        tx.add_structure(DeviceTag::parse("+PNL")?, "Spare panel", true)?;
        let page = tx.add_page("Motor start")?;
        let device = tx.add_device(DeviceTag::parse("=A1+CAB-K1")?, "Contactor")?;
        let symbol = library.get("iec/safety/relay").expect("symbol");
        let pins = symbol
            .connections
            .iter()
            .map(|c| Pin::new(c.id.clone(), c.at[0], c.at[1]))
            .collect();
        tx.place_symbol(
            page,
            symbol.id.as_str(),
            Placement::at(Point::new(100.0, 80.0)),
            pins,
            SymbolRole::Device { device, main: true },
        )?;
        Ok(())
    })
    .expect("fixture builds");
    let _ = std::fs::remove_file(&path);
    Session::create(&path, doc.project()).expect("project file");
    println!("wrote {}", path.display());
}
