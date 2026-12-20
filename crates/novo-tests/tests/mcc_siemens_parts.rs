//! The Siemens rows of the MCC kit (`mcc-siemens.parts.toml`): accepted by the add-on reader; the rows read by
//! hand (soft starter, 3KD switch-disconnector, 8US busbar supports) claim `maker_datasheet`; the breaker row is estimated.

use std::path::Path;

use novo_parts::parse_parts_file;

#[test]
fn the_siemens_rows_are_accepted_and_only_the_checked_one_claims_a_data_sheet() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/mcc-kit/pack/data/parts/mcc-siemens.parts.toml");
    let rows = parse_parts_file(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(rows.len(), 4);
    for row in &rows {
        let read = ["3RW5225-1AC05", "3KD4232-0PE10-0", "8US1923-5CA02"];
        let want = if read.contains(&row.order_number.as_str()) {
            "MakerDatasheet"
        } else {
            "Estimated"
        };
        for key in row.data.keys() {
            assert_eq!(
                format!("{:?}", row.source_of(key)),
                want,
                "{} {key}",
                row.order_number
            );
        }
        let note = &row.provenance.as_ref().unwrap().licence_note;
        assert!(
            note.contains("https://"),
            "{} names no source link",
            row.order_number
        );
    }
}
