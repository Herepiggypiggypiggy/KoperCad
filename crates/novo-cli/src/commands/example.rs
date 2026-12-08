//! `kopercad-cli example new` and `example build`: the example spec pipeline
//! (`docs/examples/PIPELINE.md`). A spec folder (`examples/<id>/`) is the source of an example;
//! `build` turns it into a project file the same way every time.

use std::io::Write;
use std::path::Path;

use novo_core::Document;
use novo_examples::spec::{self, Spec};
use novo_examples::spec_validate::validate;
use novo_storage::ProjectFile;

use crate::commands::print;
use crate::{Failure, exit};

/// `example new <id>`: writes the skeleton under `<dir>/<id>/`. Never over an existing folder.
pub(crate) fn new(id: &str, dir: &Path, out: &mut dyn Write) -> Result<i32, Failure> {
    let valid = !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !valid {
        return Err(Failure::new(
            exit::USAGE,
            "the example id is lowercase letters, digits and dashes (door, pump-station)",
        ));
    }
    let target = dir.join(id);
    if target.exists() {
        return Err(Failure::new(
            exit::WRITE,
            format!("{} already exists; nothing was written", target.display()),
        ));
    }
    std::fs::create_dir_all(&target).map_err(|e| write_failure(&target, &e))?;
    for (name, text) in spec::skeleton(id) {
        let path = target.join(name);
        std::fs::write(&path, text).map_err(|e| write_failure(&path, &e))?;
    }
    print(
        out,
        &format!(
            "Wrote the skeleton of {id} to {}. Fill example.toml, devices.toml, drawing.toml and \
             wiring.toml, then run: kopercad-cli example build {} --output {id}.kopercad",
            target.display(),
            target.display()
        ),
    )?;
    Ok(exit::OK)
}

fn write_failure(path: &Path, e: &std::io::Error) -> Failure {
    Failure::new(exit::WRITE, format!("cannot write {}: {e}", path.display()))
}

/// `example build <folder>`: checks the spec, builds the project and, with `output`, writes it
/// as a new project file (never over an existing one).
pub(crate) fn build(
    folder: &Path,
    output: Option<&Path>,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    let spec = Spec::load(folder).map_err(|e| Failure::new(exit::READ, e.to_string()))?;
    let problems = validate(&spec);
    if !problems.is_empty() {
        for p in &problems {
            print(out, &format!("problem: {p}"))?;
        }
        return Ok(exit::PROBLEMS);
    }
    let mut doc = Document::default();
    let built = novo_examples::build::build_spec(&mut doc, &spec)
        .map_err(|e| Failure::new(exit::PROBLEMS, e.to_string()))?;
    let p = doc.project();
    print(
        out,
        &format!(
            "{}: {} pages, {} devices, {} wires; enclosure {}{}",
            spec.example.name,
            p.pages().count(),
            p.devices().count(),
            p.wires().count(),
            built.enclosure,
            built.fill.map_or(String::new(), |f| format!(
                ", plate fill {:.0} %",
                (f.max(0.0) * 100.0)
            )),
        ),
    )?;
    if let Some(path) = output {
        if path.exists() {
            return Err(Failure::new(
                exit::WRITE,
                format!("{} already exists; it was not replaced", path.display()),
            ));
        }
        ProjectFile::create(path, doc.project()).map_err(|e| {
            Failure::new(exit::WRITE, format!("cannot write {}: {e}", path.display()))
        })?;
        print(out, &format!("Wrote {}", path.display()))?;
    }
    Ok(exit::OK)
}
