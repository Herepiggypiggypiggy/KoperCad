//! The design review project of the crane kit's two-crane example
//! (`addons/crane-kit/pack/data/examples/two-crane-runway/defects.toml`): every defect plants on
//! the clean example and changes it, all of them plant together, and a full findings file scores
//! a clean sweep. The kit example is read as an add-on would carry it (spec folder plus defects).

use std::path::{Path, PathBuf};

use novo_core::{Document, Project};
use novo_examples::{
    build::build_spec,
    defects::{self, Defects, Findings},
    external,
};

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/crane-kit/pack/data/examples/two-crane-runway")
}

fn clean() -> (Document, Defects) {
    let dir = folder();
    let read = |_: &str, path: &str| {
        std::fs::read_to_string(dir.join(path.rsplit('/').next().unwrap()))
            .map_err(|e| e.to_string())
    };
    let ex =
        external::load_one("crane-kit", "two-crane-runway/example.toml", &read).expect("loads");
    let list = ex.defects.clone().expect("the example has a defects.toml");
    let mut doc = Document::new(Project::new(""));
    build_spec(&mut doc, &ex.spec).expect("builds");
    (doc, list)
}

#[test]
fn every_kit_defect_changes_the_example_and_they_plant_together() {
    let (base, list) = clean();
    assert_eq!(list.example, "two-crane-runway");
    assert_eq!(list.defects.len(), 9);
    let kinds: std::collections::BTreeSet<_> = list.defects.iter().map(|d| d.kind).collect();
    assert_eq!(
        kinds.len(),
        7,
        "every kind is planted once or more: {kinds:?}"
    );
    let clean_json = base.project().to_json();
    for d in &list.defects {
        let one = Defects {
            defects: vec![d.clone()],
            ..list.clone()
        };
        let mut doc = Document::new(base.project().clone());
        defects::plant(&mut doc, &one).unwrap_or_else(|e| panic!("{e}"));
        assert_ne!(
            doc.project().to_json(),
            clean_json,
            "{} changed nothing",
            d.id
        );
    }
    let mut all = Document::new(base.project().clone());
    defects::plant(&mut all, &list).expect("all plant together");
    assert_eq!(
        base.project().to_json(),
        clean_json,
        "the clean project is untouched"
    );
}

#[test]
fn the_jumper_defect_draws_a_wire_across_the_stop_contact() {
    let (base, list) = clean();
    let before = base.project().wires().count();
    let jumper = Defects {
        defects: list
            .defects
            .iter()
            .filter(|d| d.id == "D3")
            .cloned()
            .collect(),
        ..list
    };
    let mut doc = Document::new(base.project().clone());
    defects::plant(&mut doc, &jumper).unwrap();
    assert_eq!(doc.project().wires().count(), before + 1);
}

#[test]
fn naming_every_defect_scores_a_clean_sweep() {
    let (_, list) = clean();
    let mut text = String::new();
    for d in &list.defects {
        text.push_str(&format!(
            "[[finding]]\nsubject = \"{}\"\nkind = \"{}\"\ntext = \"x\"\n\n",
            d.subject,
            d.kind.word()
        ));
    }
    let g = defects::grade(&list, &Findings::parse(&text).unwrap());
    assert!(g.clean_sweep(), "{g:?}");
    assert_eq!(g.score(), 100);
}
