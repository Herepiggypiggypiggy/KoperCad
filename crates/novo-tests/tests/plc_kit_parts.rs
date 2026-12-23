//! The module rows of the PLC kit (`addons/plc-kit/pack/data/parts`, schema `docs/parts/plc-modules.md`):
//! the add-on reader accepts every file, and every row follows the module rules: a known role, a
//! channel layout that fits the role, the supply and heat figures its role needs, and a source note.

use std::path::Path;

use novo_core::Value;
use novo_parts::{CatalogPart, parse_parts_file};
use novo_plc::layout::{CardLayout, ChannelType};

const ROLES: &[&str] = &[
    "cpu",
    "di",
    "dq",
    "ai",
    "ao",
    "mixed_io",
    "comm",
    "psu",
    "coupler",
    "remote_io",
    "hmi",
    "safety",
];

fn rows() -> Vec<(String, CatalogPart)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../addons/plc-kit/pack/data/parts");
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if !path.to_string_lossy().ends_with(".parts.toml") {
            continue;
        }
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(&path).unwrap();
        for row in parse_parts_file(&text).unwrap_or_else(|e| panic!("{name}: {e}")) {
            out.push((name.clone(), row));
        }
    }
    out
}

fn text(row: &CatalogPart, key: &str) -> Option<String> {
    match row.data.get(key) {
        Some(Value::Text(t)) => Some(t.clone()),
        _ => None,
    }
}

fn has(row: &CatalogPart, key: &str) -> bool {
    row.data.get(key).is_some()
}

#[test]
fn the_kit_has_module_rows() {
    assert!(!rows().is_empty());
}

#[test]
fn every_row_follows_the_module_rules() {
    for (file, row) in rows() {
        let who = format!("{file}: {}", row.order_number);
        let role = text(&row, "plc_role").unwrap_or_else(|| panic!("{who}: no plc_role"));
        assert!(ROLES.contains(&role.as_str()), "{who}: unknown role {role}");
        assert!(has(&row, "plc_family"), "{who}: no plc_family");
        assert!(has(&row, "power_loss_w"), "{who}: no power_loss_w (heat)");
        if role != "psu" {
            assert!(has(&row, "supply_voltage_v"), "{who}: no supply_voltage_v");
            assert!(has(&row, "supply_current_a"), "{who}: no supply_current_a");
        } else {
            assert!(
                has(&row, "output_voltage_v"),
                "{who}: a psu gives a voltage"
            );
            assert!(
                has(&row, "output_current_a"),
                "{who}: a psu gives a current"
            );
        }
        let layout = text(&row, "plc.channels");
        let io = ["di", "dq", "ai", "ao", "mixed_io", "remote_io"].contains(&role.as_str());
        assert_eq!(layout.is_some(), io, "{who}: channels fit the role {role}");
        if let Some(l) = layout {
            let parsed: CardLayout = l
                .parse()
                .unwrap_or_else(|e| panic!("{who}: layout {l}: {e}"));
            let kinds: Vec<ChannelType> = parsed.channels().iter().map(|c| c.kind).collect();
            let all = |want: ChannelType| kinds.iter().all(|k| *k == want);
            match role.as_str() {
                "di" => assert!(
                    all(ChannelType::DigitalInput),
                    "{who}: di with other channels"
                ),
                "dq" => assert!(
                    all(ChannelType::DigitalOutput),
                    "{who}: dq with other channels"
                ),
                "ai" => assert!(
                    all(ChannelType::AnalogInput),
                    "{who}: ai with other channels"
                ),
                "ao" => assert!(
                    all(ChannelType::AnalogOutput),
                    "{who}: ao with other channels"
                ),
                _ => {}
            }
        }
        if role == "dq" {
            assert!(
                has(&row, "channel_current_a"),
                "{who}: dq needs channel_current_a"
            );
        }
        let note = row
            .provenance
            .as_ref()
            .map(|p| p.licence_note.clone())
            .unwrap_or_default();
        assert!(
            note.contains("http") || note.to_lowercase().contains("not read"),
            "{who}: the source note needs a link or must say the values are not read"
        );
    }
}
