//! Goldens: small deterministic text files per example (`examples/<id>/golden/`) that the G-golden
//! gate compares and `example update-golden` rewrites.

use std::collections::BTreeMap;
use std::path::Path;

use novo_core::Project;
use novo_reports::{CsvOptions, Report};

use super::{Cell, ExampleSpec, Roots, Status};

fn fnv1a(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn csv(output: &novo_reports::ReportOutput) -> String {
    let options = CsvOptions {
        bom: false,
        ..CsvOptions::default()
    };
    // Same line endings on every platform, so a golden written on Windows matches on Linux.
    novo_reports::to_csv(output, &options).replace("\r\n", "\n")
}

/// The golden files of a built project, by file name.
pub fn files(p: &Project) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let json = p.to_json();
    out.insert(
        "summary.txt".to_owned(),
        format!(
            "project json: {} bytes, fnv1a {:016x}\npages {}\ndevices {}\nwires {}\nterminals {}\ncables {}\nparts {}\n",
            json.len(),
            fnv1a(&json),
            p.pages().count(),
            p.devices().count(),
            p.wires().count(),
            p.terminals().count(),
            p.cables().count(),
            p.parts().count()
        ),
    );
    let mut problems: Vec<String> = novo_checks::check(p)
        .iter()
        .map(|x| format!("{:?} {}: {}", x.severity, x.kind.key(), x.message))
        .collect();
    problems.sort();
    out.insert("checks.txt".to_owned(), problems.join("\n") + "\n");
    out.insert(
        "bom.csv".to_owned(),
        csv(&novo_reports::BillOfMaterials.generate(p)),
    );
    out.insert(
        "wires.csv".to_owned(),
        csv(&novo_reports::WireList.generate(p)),
    );
    let lib = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
    if !novo_plc::PlcIndex::build(p, lib).cards().is_empty() {
        out.insert("io.csv".to_owned(), csv(&novo_reports::IoList.generate(p)));
    }
    out
}

pub(super) fn dir(spec: &ExampleSpec, roots: &Roots) -> std::path::PathBuf {
    roots.repo.join("examples").join(spec.id).join("golden")
}

/// Writes the goldens, replacing the directory's files; returns the file names written.
pub fn write(spec: &ExampleSpec, roots: &Roots, p: &Project) -> std::io::Result<Vec<String>> {
    let dir = dir(spec, roots);
    std::fs::create_dir_all(&dir)?;
    for e in std::fs::read_dir(&dir)?.filter_map(Result::ok) {
        std::fs::remove_file(e.path())?;
    }
    let files = files(p);
    for (name, text) in &files {
        std::fs::write(dir.join(name), text)?;
    }
    Ok(files.into_keys().collect())
}

fn read(dir: &Path, name: &str) -> Option<String> {
    std::fs::read_to_string(dir.join(name))
        .ok()
        .map(|t| t.replace("\r\n", "\n"))
}

/// G-golden: every golden file equals what the build produces now, and no file is missing or extra.
pub(super) fn gate(spec: &ExampleSpec, p: &Project, roots: &Roots) -> Cell {
    let dir = dir(spec, roots);
    if !dir.is_dir() {
        return Cell::new(Status::Missing, format!("no examples/{}/golden/", spec.id));
    }
    let now = files(p);
    let mut differ = Vec::new();
    for (name, text) in &now {
        match read(&dir, name) {
            Some(old) if old == *text => {}
            _ => differ.push(name.clone()),
        }
    }
    let extra: Vec<String> = std::fs::read_dir(&dir)
        .map(|d| {
            d.filter_map(Result::ok)
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| !now.contains_key(n))
                .collect()
        })
        .unwrap_or_default();
    if differ.is_empty() && extra.is_empty() {
        Cell::new(Status::Done, format!("{} golden files match", now.len()))
    } else {
        Cell::new(
            Status::Missing,
            format!(
                "differ: [{}], unexpected: [{}] (rerun `example update-golden {}` only in a PR meant to change them)",
                differ.join(", "),
                extra.join(", "),
                spec.id
            ),
        )
    }
}
