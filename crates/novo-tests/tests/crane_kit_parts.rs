//! The crane parts of the crane kit (`addons/crane-kit/pack/data/parts/crane.parts.toml`, kind
//! `parts`): the file is accepted by the add-on reader, which asks for a source on every value, and
//! holds only our own planning rows: no maker, no maker type number, nothing read from a data sheet.

use std::path::Path;

use novo_parts::{DataSource, parse_parts_file};

#[test]
fn the_crane_kit_parts_file_is_accepted_and_holds_only_own_planning_rows() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/crane-kit/pack/data/parts/crane.parts.toml");
    let rows = parse_parts_file(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(rows.len(), 7);
    for row in &rows {
        assert_eq!(row.manufacturer, "Planning table", "{}", row.order_number);
        assert!(
            row.sources
                .values()
                .all(|s| matches!(s, DataSource::Estimated | DataSource::Typed)),
            "{}: a value claims a data sheet",
            row.order_number
        );
    }
}
