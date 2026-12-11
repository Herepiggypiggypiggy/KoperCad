//! Builds the "terminal entry points" QA fixture: strip -X1 with terminals 11,
//! 11.1 and 11.2 (the base next to its entry points, IEC 61666 Annex A), so
//! Check > Issues lists one "Terminal entry point designation" row.
//!
//!   cargo run -p novo-tests --example entry_point_fixture -- qa/fixtures

use novo_core::{DeviceTag, Document};
use novo_storage::Session;

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&out).unwrap();
    let mut doc = Document::default();
    doc.transact("Entry points", |tx| {
        let strip = tx.add_terminal_strip(DeviceTag::parse("-X1")?)?;
        for name in ["11", "11.1", "11.2", "12", "13"] {
            tx.add_terminal(strip, name)?;
        }
        Ok(())
    })
    .expect("fixture builds");
    let path = out.join("terminal-entry-points.kopercad");
    let _ = std::fs::remove_file(&path);
    Session::create(&path, doc.project()).expect("project file");
    println!("wrote {}", path.display());
}
