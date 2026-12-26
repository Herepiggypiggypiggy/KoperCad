//! The Siemens rows of the MCC kit (`mcc-siemens.parts.toml`): accepted by the add-on reader; every value
//! is our own planning figure and says `estimated`.

use std::path::Path;

use novo_parts::parse_parts_file;

#[test]
fn the_siemens_rows_are_accepted_and_claim_no_data_sheet() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/mcc-kit/pack/data/parts/mcc-siemens.parts.toml");
    let rows = parse_parts_file(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(rows.len(), 4);
    for row in &rows {
        for key in row.data.keys() {
            assert_eq!(
                format!("{:?}", row.source_of(key)),
                "Estimated",
                "{} {key}",
                row.order_number
            );
        }
        let note = &row.provenance.as_ref().unwrap().licence_note;
        assert!(
            !note.contains("https://"),
            "{} links a maker copy",
            row.order_number
        );
    }
}
