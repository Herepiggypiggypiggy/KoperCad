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
/// parse the files each time.
#[test]
fn listing_a_big_library_again_is_fast() {
    let (_d, lib) = lib();
    for i in 0..650 {
        lib.save(&format!("F{}", i % 13), &file(&format!("Macro {i}")))
            .unwrap();
    }
    assert_eq!(lib.list().0.len(), 650);
    let start = std::time::Instant::now();
    for _ in 0..10 {
        assert_eq!(lib.list().0.len(), 650);
    }
    let each = start.elapsed() / 10;
    assert!(
        each < std::time::Duration::from_millis(60),
        "a cached list of 650 macros took {each:?}"
    );
}
