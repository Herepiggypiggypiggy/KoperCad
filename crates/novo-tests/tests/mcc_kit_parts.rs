//! The MCC kit parts file (`addons/mcc-kit/pack/data/parts/mcc.parts.toml`, kind `parts`): accepted
//! by the add-on reader, planning articles never claim a maker data sheet, maker rows do.

use std::path::Path;

use novo_parts::parse_parts_file;

#[test]
fn the_mcc_kit_parts_file_is_accepted_and_planning_rows_claim_no_data_sheet() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/mcc-kit/pack/data/parts/mcc.parts.toml");
    let rows = parse_parts_file(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert!(rows.len() > 60);
    let (planning, maker): (Vec<_>, Vec<_>) = rows
        .iter()
        .partition(|r| r.manufacturer == "Planning article");
    assert_eq!(maker.len(), 2);
    for row in &planning {
        assert!(
            row.order_number.starts_with("PLAN-MCC-"),
            "{}",
            row.order_number
        );
        for key in row.data.keys() {
            assert_ne!(
                format!("{:?}", row.source_of(key)),
                "MakerDatasheet",
                "{} {key}",
                row.order_number
            );
        }
        // Values only a type test can give are never invented.
        for banned in [
            "icw_ka",
            "arc_class",
            "temperature_rise_k",
            "breaking_capacity_ka",
        ] {
            assert!(
                !row.data.contains_key(banned),
                "{} has {banned}",
                row.order_number
            );
        }
    }
    for row in &maker {
        let hand_checked = row.order_number == "3RW5225-1AC05";
        for key in row.data.keys() {
            let is_data_sheet = format!("{:?}", row.source_of(key)) == "MakerDatasheet";
            assert_eq!(is_data_sheet, hand_checked, "{} {key}", row.order_number);
        }
    }
}
