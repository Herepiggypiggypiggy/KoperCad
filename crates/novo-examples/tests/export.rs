//! Exporting a built example as spec files and building those files again gives the same circuit.

use novo_core::{Document, Project};
use novo_examples::spec::{Spec, SpecSources};
use novo_examples::spec_export::export;
use novo_examples::spec_validate::validate;

fn counts(p: &Project) -> [usize; 6] {
    [
        p.pages().count(),
        p.devices().count(),
        p.wires().count(),
        p.cables().count(),
        p.terminals().count(),
        p.all::<novo_core::SymbolInstance>().count(),
    ]
}

#[test]
fn an_exported_example_builds_the_same_circuit() {
    for id in ["motor-starter", "pump-station", "roller-door", "conveyor-line"] {
        let entry = novo_examples::registry()
            .into_iter()
            .find(|s| s.id == id)
            .unwrap();
        let mut doc = Document::new(Project::new(""));
        (entry.build)(&mut doc).unwrap();
        let out = export(doc.project(), id);
        let spec = Spec::parse(&SpecSources {
            example: &out.example,
            devices: &out.devices,
            drawing: &out.drawing,
            wiring: &out.wiring,
            cabinet: &out.cabinet,
        })
        .unwrap_or_else(|e| panic!("{id}: {e}"));
        let problems = validate(&spec);
        assert!(problems.is_empty(), "{id}: {problems:?}");
        let mut again = Document::new(Project::new(""));
        novo_examples::build::build_spec(&mut again, &spec).unwrap_or_else(|e| panic!("{id}: {e}"));
        assert_eq!(counts(doc.project()), counts(again.project()), "{id}");
    }
}

#[test]
fn the_written_files_carry_no_empty_defaults() {
    let entry = novo_examples::registry()
        .into_iter()
        .find(|s| s.id == "motor-starter")
        .unwrap();
    let mut doc = Document::new(Project::new(""));
    (entry.build)(&mut doc).unwrap();
    let out = export(doc.project(), "motor-starter");
    // The written files carry no empty defaults.
    assert!(!out.drawing.contains("via = []"));
    assert!(!out.devices.contains("[device.props]\n\n"));
}
