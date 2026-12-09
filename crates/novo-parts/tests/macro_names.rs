//! Macro names that would become hidden files are refused with a reason, a
//! pack's members get the version check, and the list cache follows the disk.

use novo_core::{BlockDefinition, BlockDefinitionId};
use novo_parts::{MacroError, MacroFile, MacroLibrary, OnConflict};

fn file(name: &str) -> MacroFile {
    MacroFile::new(BlockDefinition {
        id: BlockDefinitionId(1),
        name: name.into(),
        description: String::new(),
        parameters: vec![],
        members: vec![],
        source: None,
        properties: Default::default(),
    })
}

fn lib() -> (tempfile::TempDir, MacroLibrary) {
    let dir = tempfile::tempdir().unwrap();
    let lib = MacroLibrary::new(dir.path().join("Macros"), "user");
    (dir, lib)
}

#[test]
fn names_that_become_hidden_files_are_refused_with_a_reason() {
    let (_d, lib) = lib();
    for name in ["../../evil", ".hidden", "  .x", ".trash"] {
        let err = lib.save("", &file(name)).unwrap_err();
        assert!(
            matches!(err, MacroError::BadNameWhy { .. }),
            "{name}: {err:?}"
        );
        assert!(err.to_string().contains("dot"), "{err}");
    }
    assert!(lib.list().0.is_empty());
    assert!(!lib.root().exists() || std::fs::read_dir(lib.root()).unwrap().next().is_none());
}

#[test]
fn folders_cannot_be_dot_folders_either() {
    let (_d, lib) = lib();
    assert!(lib.save(".trash", &file("A")).is_err());
    assert!(lib.save("ok/.hidden", &file("A")).is_err());
    assert!(lib.create_folder(".x").is_err());
    assert!(lib.save("ok", &file("A")).is_ok());
}

#[test]
fn a_pack_member_from_a_newer_version_is_refused() {
    let (_d, lib) = lib();
    let mut newer = file("Future");
    newer.version = 99;
    let pack = serde_json::json!({
        "format": "kopercad-macro-pack",
        "version": 1,
        "macros": [{ "folder": "", "file": newer }],
    });
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("p.kcmacropack");
    std::fs::write(&source, pack.to_string()).unwrap();
    let err = lib.import(&source, "", OnConflict::KeepBoth).unwrap_err();
    assert!(
        matches!(err, MacroError::TooNew { found: 99, .. }),
        "{err:?}"
    );
    assert!(lib.list().0.is_empty());
}

#[test]
fn a_pack_member_with_a_wrong_format_is_refused() {
    let (_d, lib) = lib();
    let mut bad = file("Odd");
    bad.format = "something-else".into();
    let pack = serde_json::json!({
        "format": "kopercad-macro-pack",
        "version": 1,
        "macros": [{ "folder": "", "file": bad }],
    });
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("p.kcmacropack");
    std::fs::write(&source, pack.to_string()).unwrap();
    assert!(matches!(
        lib.import(&source, "", OnConflict::KeepBoth),
        Err(MacroError::Format { .. })
    ));
}

#[test]
fn the_list_cache_follows_changes_on_disk() {
    let (_d, lib) = lib();
    lib.save("", &file("One")).unwrap();
    assert_eq!(lib.list().0.len(), 1);
    // Changed behind the library's back: bigger file, new description.
    let path = lib.root().join("One.kcmacro");
    let mut changed = file("One");
    changed.description = "now with a longer description".into();
    std::fs::write(&path, changed.to_json()).unwrap();
    assert_eq!(lib.list().0[0].description, "now with a longer description");
    // Broken, then removed.
    std::fs::write(&path, "{bad").unwrap();
    let (entries, problems) = lib.list();
    assert!(entries.is_empty());
    assert_eq!(problems.len(), 1);
    std::fs::remove_file(&path).unwrap();
    let (entries, problems) = lib.list();
    assert!(entries.is_empty() && problems.is_empty());
}

/// Guard for the per-frame list: 650 macros listed again and again must not
/// parse the files each time. Proved by what the cache returns, not by a clock:
/// a file rewritten with the same size and the same modified time (so the
/// cache cannot tell) still lists under its old name when the list is cached,
/// and a different size is picked up.
#[test]
fn listing_a_big_library_again_is_cached() {
    let (_d, lib) = lib();
    for i in 0..650 {
        lib.save(&format!("F{}", i % 13), &file(&format!("Macro {i:03}")))
            .unwrap();
    }
    let (first, _) = lib.list();
    assert_eq!(first.len(), 650);
    let target = first
        .iter()
        .find(|e| e.name == "Macro 000")
        .expect("the first macro");
    let path = lib.root().join(&target.path);
    let old = std::fs::read(&path).unwrap();
    let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
    // Same length, other name, same modified time.
    let text = String::from_utf8(old.clone()).unwrap();
    let swapped = text.replace("Macro 000", "Macro XYZ");
    assert_eq!(swapped.len(), old.len());
    std::fs::write(&path, swapped).unwrap();
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    let names = |l: &(Vec<novo_parts::MacroEntry>, Vec<novo_parts::MacroError>)| {
        l.0.iter().map(|e| e.name.clone()).collect::<Vec<_>>()
    };
    let again = lib.list();
    assert_eq!(
        names(&again),
        names(&(first.clone(), Vec::new())),
        "an unchanged stamp is served from the cache, not parsed again"
    );
}
