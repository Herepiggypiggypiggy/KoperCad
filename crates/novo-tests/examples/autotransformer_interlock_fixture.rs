//! Builds the autotransformer interlock QA fixture: the "Autotransformer starter" placed on a page
//! with the autotransformer contactor's break contact (-K2) taken out of the run contactor's coil
//! circuit, so the run contactor can close with the winding energized. Issues names the pair.
//!
//!   cargo run -p novo-tests --example autotransformer_interlock_fixture -- qa/fixtures
//!
//! Writes `OUT_DIR/autotransformer-interlock.kopercad`.

use novo_core::{BlockDefinitionId, Document, Point, Project, Record, SymbolRole};
use novo_parts::starter_macros;
use novo_storage::Session;

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&out).unwrap();
    let file = starter_macros()
        .into_iter()
        .map(|(_, f)| f)
        .find(|f| f.name == "Autotransformer starter")
        .expect("starter");
    let mut doc = Document::new(Project::new("Autotransformer starter"));
    doc.transact("place", |tx| {
        let page = tx.add_page("1")?;
        let mut definition = file.definition.clone();
        definition.id = BlockDefinitionId(9_000_000);
        let def = definition.id;
        tx.insert_record(Record::BlockDefinition(definition))?;
        tx.place_block(def, page, Point::new(20.0, 20.0), vec![])?;
        Ok(())
    })
    .expect("place");
    let id = doc
        .project()
        .symbols()
        .find(|s| {
            s.symbol.0.as_str() == "iec/contacts/nc"
                && matches!(s.role, SymbolRole::Device { device, .. }
                    if doc.project().device(device).is_some_and(|d| d.tag.to_string() == "-K2"))
        })
        .map(|s| s.id)
        .expect("-K2 break contact");
    doc.transact("Take the interlock out", |tx| tx.remove(id))
        .expect("remove");
    let path = out.join("autotransformer-interlock.kopercad");
    let _ = std::fs::remove_file(&path);
    Session::create(&path, doc.project()).expect("project file");
    println!("wrote {}", path.display());
}
