//! The maker parts add-on: every row is accepted by the add-on reader, names its source with a link,
//! says that nobody has second-read it unless someone has, and no part is listed twice.

use std::collections::HashMap;
use std::path::Path;

use novo_parts::parse_parts_file;

#[test]
fn every_maker_parts_row_is_accepted_linked_and_unique() {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../addons/maker-parts/pack/data/parts");
    let mut seen = HashMap::new();
    let mut files = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if !path.to_string_lossy().ends_with(".parts.toml") {
            continue;
        }
        files += 1;
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let rows = parse_parts_file(&std::fs::read_to_string(&path).unwrap())
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        for row in rows {
            let part = format!("{} {}", row.manufacturer, row.order_number);
            let note = &row.provenance.as_ref().unwrap().licence_note;
            assert!(
                note.contains("https://"),
                "{name}: {part} names no source link"
            );
            for blocked in ["rexel-cdn.com", "media.distributordatasolutions.com"] {
                assert!(!note.contains(blocked), "{name}: {part} cites {blocked}");
            }
            assert!(
                !row.letter_codes.is_empty(),
                "{name}: {part} has no letter code"
            );
            if !row.terminals.is_empty() {
                assert!(
                    row.sources.contains_key("connection_data"),
                    "{name}: {part} does not say where its connection data came from"
                );
            }
            if let Some(first) = seen.insert(part.clone(), name.clone()) {
                panic!("{part} is in both {first} and {name}");
            }
        }
    }
    assert!(files > 0, "no parts files");
}
