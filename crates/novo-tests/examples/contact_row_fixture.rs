//! Builds the contact row QA fixture: the coil of -K1 on page 1 and three
//! normally open contacts of -K1 side by side on page 2, each showing where
//! the coil is (PR 2606: one tag for the row, the references at one place).
//!
//!   cargo run -p novo-tests --example contact_row_fixture -- qa/fixtures
//!
//! Writes `OUT_DIR/contact-row-xref.kopercad`.

use novo_core::{DeviceTag, Document, Rotation};
use novo_editor::catalog::Catalog;
use novo_editor::edit::PlaceOptions;
use novo_storage::Session;
use novo_tests::text_stress::Builder;

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&out).unwrap();
    let catalog = Catalog::builtin();
    let mut doc = Document::default();
    doc.transact("Contact row", |tx| {
        let mut b = Builder {
            tx,
            catalog: &catalog,
        };
        let r0 = (Rotation::R0, false);
        let opts = PlaceOptions {
            parent: DeviceTag::parse("-K1").ok(),
            ..PlaceOptions::new()
        };
        let control = b.page("1")?;
        let power = b.page("2")?;
        b.put(control, "iec/coils/relay", (80.0, 50.0), r0, &opts);
        for x in [60.0, 72.0, 84.0] {
            b.put(power, "iec/contacts/no", (x, 50.0), r0, &opts);
        }
        Ok(())
    })
    .expect("fixture builds");
    let path = out.join("contact-row-xref.kopercad");
    let _ = std::fs::remove_file(&path);
    Session::create(&path, doc.project()).expect("project file");
    println!("wrote {}", path.display());
}
