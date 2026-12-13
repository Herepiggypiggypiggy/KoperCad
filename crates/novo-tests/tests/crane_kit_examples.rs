//! The crane examples of the crane kit (`addons/crane-kit/pack/data/examples/<id>/`, kind
//! `example`): the program no longer carries them, the kit is their home. Each loads and builds
//! through the add-on reader, and the scorecard sees it through `novo_examples::external_registry`.

use std::path::{Path, PathBuf};

use novo_core::{Document, Project};
use novo_examples::{build::build_spec, external};

const IDS: [&str; 7] = [
    "crane-cabinet",
    "crane-cabinet-vfd-hoist",
    "crane-simulation",
    "gantry-crane",
    "jib-crane",
    "monorail-hoist",
    "two-crane-runway",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn files(dir: &Path, base: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            files(&p, base, out);
        } else {
            out.push(p.strip_prefix(base).unwrap().to_owned());
        }
    }
}

#[test]
fn the_kit_examples_build_through_the_add_on_reader_and_are_on_the_scorecard() {
    for id in IDS {
        let kit = root().join("addons/crane-kit/pack/data/examples").join(id);
        let mut list = Vec::new();
        files(&kit, &kit, &mut list);
        assert!(list.len() >= 8, "{id}: the folder looks empty");
        let read = |_: &str, path: &str| {
            std::fs::read_to_string(kit.join(path.trim_start_matches(&format!("{id}/"))))
                .map_err(|e| e.to_string())
        };
        let ex = external::load_one("crane-kit", &format!("{id}/example.toml"), &read)
            .unwrap_or_else(|e| panic!("{id}: {e:?}"));
        assert_eq!(ex.id, id);
        let mut doc = Document::new(Project::new(""));
        build_spec(&mut doc, &ex.spec).unwrap_or_else(|e| panic!("{id}: {e}"));
        assert!(
            doc.project().devices().count() > 20,
            "{id}: too few devices"
        );
    }
    let ids: Vec<&str> = novo_examples::all_examples(&root())
        .iter()
        .map(|s| s.id)
        .collect();
    for id in IDS {
        assert!(ids.contains(&id), "{id} is not on the scorecard");
    }
}
