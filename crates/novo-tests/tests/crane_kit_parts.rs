//! The crane parts of the crane kit (`addons/crane-kit/pack/data/parts/crane.parts.toml`, kind
//! `parts`): the file is accepted by the add-on reader, which asks for a source on every value,
//! and each row agrees with the program's starter catalogue wherever both carry a value.

use std::path::Path;

use novo_parts::Catalog;
use novo_parts::parse_parts_file;

#[test]
fn the_crane_kit_parts_file_is_accepted_and_agrees_with_the_starter_catalogue() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/crane-kit/pack/data/parts/crane.parts.toml");
    let rows = parse_parts_file(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(rows.len(), 7);
    let starter = Catalog::starter();
    for row in &rows {
        let core = starter
            .find(&row.manufacturer, &row.order_number)
            .unwrap_or_else(|| panic!("{} is not in the starter catalogue", row.order_number));
        for (key, value) in &row.data {
            assert_eq!(
                core.data.get(key),
                Some(value),
                "{}: {key} differs from the starter catalogue",
                row.order_number
            );
        }
        assert_eq!(core.dimensions, row.dimensions, "{}", row.order_number);
    }
}
