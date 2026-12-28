//! No part is listed twice. A catalogue keeps the last row of a maker and
//! order number, so a second row changes nothing a user sees until the two
//! differ: the files are read here as written.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// Adds the rows of one file and names each maker and order number that
/// `seen` already holds. A row of another file of the same pack may repeat one
/// that says the same about the part.
fn add(file: &Path, rows: &[Value], seen: &mut BTreeMap<String, (PathBuf, Value)>) -> Vec<String> {
    let mut twice = Vec::new();
    for row in rows {
        let key = format!("{} {}", row["manufacturer"], row["order_number"]);
        let data = row["data"].clone();
        if let Some((first, held)) = seen.get(&key)
            && (first == file || *held != data)
        {
            twice.push(format!("{key}: {} and {}", first.display(), file.display()));
        }
        seen.insert(key, (file.to_path_buf(), data));
    }
    twice
}

#[test]
fn no_built_in_part_is_listed_twice() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("catalog");
    let mut seen = BTreeMap::new();
    let mut twice = Vec::new();
    for name in ["starter.json", "generic.json", "library-gaps.json"] {
        let text = std::fs::read_to_string(folder.join(name)).unwrap();
        let file: Value = serde_json::from_str(&text).unwrap();
        for row in file["parts"].as_array().unwrap() {
            let key = format!("{} {}", row["manufacturer"], row["order_number"]);
            if seen.insert(key.clone(), name).is_some() {
                twice.push(key);
            }
        }
    }
    assert!(twice.is_empty(), "listed twice: {twice:?}");
}

#[test]
fn no_add_on_pack_lists_a_part_twice() {
    let addons = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../addons");
    let mut files_read = 0;
    let mut twice = Vec::new();
    for pack in std::fs::read_dir(addons).unwrap() {
        let folder = pack.unwrap().path().join("pack/data/parts");
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        let mut files: Vec<_> = entries.map(|e| e.unwrap().path()).collect();
        files.sort();
        let mut seen = BTreeMap::new();
        for file in files {
            if !file.to_string_lossy().ends_with(".parts.toml") {
                continue;
            }
            let text = std::fs::read_to_string(&file).unwrap();
            let table: toml::Table = toml::from_str(&text).unwrap();
            let json = serde_json::to_value(&table).unwrap();
            twice.extend(add(&file, json["part"].as_array().unwrap(), &mut seen));
            files_read += 1;
        }
    }
    assert!(files_read > 0, "no add-on parts file was read");
    assert!(twice.is_empty(), "listed twice: {twice:?}");
}
