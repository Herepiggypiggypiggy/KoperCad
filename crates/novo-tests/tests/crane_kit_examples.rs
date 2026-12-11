//! The crane examples of the crane kit (`addons/crane-kit/pack/data/examples/<id>/`, kind
//! `example`): every file is the same as in the program's own `examples/<id>/` (until K10 takes the
//! core copy away), and the example loads and builds through the add-on reader.

use std::path::{Path, PathBuf};

use novo_core::{Document, Project};
use novo_examples::{build::build_spec, external};

const IDS: [&str; 2] = ["crane-cabinet", "crane-simulation"];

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
fn the_kit_examples_are_the_core_examples_and_build_through_the_add_on_reader() {
    for id in IDS {
        let core = root().join("examples").join(id);
        let kit = root().join("addons/crane-kit/pack/data/examples").join(id);
        let mut list = Vec::new();
        files(&core, &core, &mut list);
        assert!(list.len() >= 8, "{id}: the folder looks empty");
        for f in &list {
            // A Windows checkout may turn the line ends into CRLF: same text, whatever the ends.
            let text = |p: PathBuf| {
                std::fs::read_to_string(&p)
                    .map(|t| t.replace("\r\n", "\n"))
                    .map_err(|_| p)
            };
            let a = text(core.join(f)).unwrap();
            let b =
                text(kit.join(f)).unwrap_or_else(|_| panic!("{id}: the kit lacks {}", f.display()));
            assert!(a == b, "{id}: {} differs from the core copy", f.display());
        }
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
}
