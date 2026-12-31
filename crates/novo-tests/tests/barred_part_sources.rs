//! No part row, in the source tree or in a packaged test fixture, cites a source whose terms forbid reuse or that
//! refuses automated access (the owner's decision of 2026-12-25). The fixtures are checked too, because a package
//! built before a row was removed still carries it.

use std::fs;
use std::path::{Path, PathBuf};

use novo_addons::package::Package;
use novo_addons::trust::TrustStore;

const BARRED_SOURCES: [&str; 13] = [
    "beckhoff.com",
    "mitsubishielectric.com",
    "abb.com",
    "//www.se.com",
    "//download.se.com",
    "//iportal.se.com",
    "schneider-electric.com",
    "hummel.com",
    "etigroup.eu",
    "teddatasheet",
    "literature.rockwellautomation.com",
    "d14aeh40s5zf9b.cloudfront.net",
    "mall.industry.siemens.com",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn entries(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(dir)
        .map(|d| d.filter_map(Result::ok).map(|e| e.path()).collect())
        .unwrap_or_default();
    found.sort();
    found
}

fn check(name: &str, text: &str, bad: &mut Vec<String>) {
    for barred in BARRED_SOURCES {
        if text.contains(barred) {
            bad.push(format!("{name} cites {barred}"));
        }
    }
}

#[test]
fn no_part_file_or_fixture_package_cites_a_barred_source() {
    let mut bad = Vec::new();
    let mut files = 0;
    let starter = root().join("crates/novo-parts/catalog/starter.json");
    check(
        "starter.json",
        &fs::read_to_string(starter).unwrap(),
        &mut bad,
    );
    for kit in entries(&root().join("addons")) {
        for path in entries(&kit.join("pack/data/parts")) {
            files += 1;
            let text = fs::read_to_string(&path).unwrap();
            check(&path.display().to_string(), &text, &mut bad);
        }
    }
    for path in entries(&root().join("qa/fixtures/addons")) {
        if path.extension().is_none_or(|e| e != "kcaddon") {
            continue;
        }
        // Fixtures that are broken on purpose do not open; they carry no parts.
        let Ok(package) = Package::read(&fs::read(&path).unwrap(), &TrustStore::default()) else {
            continue;
        };
        for (file, bytes) in &package.files {
            if file.starts_with("data/parts/") {
                files += 1;
                let name = format!("{} {file}", path.display());
                check(&name, &String::from_utf8_lossy(bytes), &mut bad);
            }
        }
    }
    assert!(files > 20, "only {files} part files found");
    assert!(bad.is_empty(), "{bad:#?}");
}
