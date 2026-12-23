//! Every wizard in the kit packs under `addons/` is read by this program: a wizard that fails its
//! checks (a help text over the limit, a range outside the generator) is silently left out of the
//! kit at run time, so its command disappears.

use novo_addons::kit_content::{generators::GENERATORS, wizard::Wizard};

#[test]
fn every_shipped_kit_wizard_parses_and_checks() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../addons");
    let mut seen = 0;
    let mut bad = Vec::new();
    for kit in std::fs::read_dir(&root).unwrap().flatten() {
        let dir = kit.path().join("pack/data/wizards");
        let Ok(files) = std::fs::read_dir(&dir) else {
            continue;
        };
        for f in files.flatten() {
            let path = f.path();
            if !path.to_string_lossy().ends_with(".wizard.toml") {
                continue;
            }
            seen += 1;
            let text = std::fs::read_to_string(&path).unwrap();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            match Wizard::parse(&text, GENERATORS) {
                Ok(w) => {
                    if let Err(e) = w.check(GENERATORS) {
                        bad.push(format!("{name}: {e}"));
                    }
                }
                Err(e) => bad.push(format!("{name}: {e}")),
            }
        }
    }
    assert!(seen >= 6, "found {seen} wizards");
    assert!(
        bad.is_empty(),
        "wizards the program would leave out:\n{}",
        bad.join("\n")
    );
}
