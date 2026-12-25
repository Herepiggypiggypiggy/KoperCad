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
    "accessory",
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
    row.data.contains_key(key)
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
        if role != "accessory" {
            assert!(has(&row, "power_loss_w"), "{who}: no power_loss_w (heat)");
        }
        if role == "psu" {
            // A load supply gives a 24 V output; a system supply feeds the backplane.
            assert!(
                has(&row, "backplane_supply_w")
                    || has(&row, "output_voltage_v") && has(&row, "output_current_a"),
                "{who}: a psu gives a voltage and current, or backplane power"
            );
        } else if role != "accessory" {
            assert!(
                has(&row, "supply_current_a")
                    || has(&row, "backplane_current_a")
                    || has(&row, "backplane_power_w"),
                "{who}: no current or power draw"
            );
            assert_eq!(
                has(&row, "supply_current_a"),
                has(&row, "supply_voltage_v"),
                "{who}: a supply current needs its voltage"
            );
        }
        let layout = text(&row, "plc.channels");
        let io = ["di", "dq", "ai", "ao", "mixed_io", "remote_io"].contains(&role.as_str());
        // A CPU with onboard I/O and a fail-safe module have channels of their own.
        let may = ["cpu", "safety"].contains(&role.as_str());
        assert!(
            layout.is_some() == io || may,
            "{who}: channels fit the role {role}"
        );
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
                    kinds.iter().all(|k| matches!(
                        k,
                        ChannelType::DigitalOutput | ChannelType::RelayOutput
                    )),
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

fn number(row: &CatalogPart, key: &str) -> Option<f64> {
    match row.data.get(key) {
        Some(Value::Float(v)) => Some(*v),
        Some(Value::Int(v)) => Some(*v as f64),
        _ => None,
    }
}

fn row(order: &str) -> CatalogPart {
    rows()
        .into_iter()
        .map(|(_, r)| r)
        .find(|r| r.order_number == order)
        .unwrap_or_else(|| panic!("{order} is not in the library"))
}

/// Figures checked by hand against the Siemens data sheets the rows name, one per kind of module.
#[test]
fn known_figures_of_the_siemens_library() {
    for (order, channels, key, value) in [
        ("6ES7214-1AG40-0XB0", "DI14 DQ10 AI2", "power_loss_w", 12.0),
        (
            "6ES7214-1BG40-0XB0",
            "DI14 RO10 AI2",
            "supply_voltage_v",
            240.0,
        ),
        ("6ES7222-1HF32-0XB0", "RO8", "channel_current_a", 2.0),
        ("6ES7521-1BH00-0AB0", "DI16", "backplane_power_w", 1.1),
        ("6ES7522-1BH01-0AB0", "DQ16", "group_current_a", 4.0),
        ("6ES7531-7KF00-0AB0", "AI8", "supply_current_a", 0.25),
        ("6ES7132-6BF01-0BA0", "DQ8", "channel_current_a", 0.5),
        ("6ES7136-6DB00-0CA0", "DQ4", "power_loss_w", 4.0),
    ] {
        let r = row(order);
        assert_eq!(
            text(&r, "plc.channels").as_deref(),
            Some(channels),
            "{order}"
        );
        assert_eq!(number(&r, key), Some(value), "{order} {key}");
    }
    assert_eq!(number(&row("6EP1333-4BA00"), "output_current_a"), Some(8.0));
    assert_eq!(
        number(&row("6ES7155-6AU01-0BN0"), "max_modules"),
        Some(32.0)
    );
    let width = |o: &str| row(o).dimensions.expect("sizes").width_mm;
    assert_eq!(width("6ES7521-1BH00-0AB0"), 35.0);
    assert_eq!(width("6ES7132-6BF01-0BA0"), 15.0);
}

#[test]
fn the_siemens_library_covers_its_families() {
    let all = rows();
    let ids: std::collections::HashSet<_> = all.iter().map(|(_, r)| r.key()).collect();
    assert_eq!(
        ids.len(),
        all.len(),
        "a part is listed twice across the files"
    );
    for (family, least) in [("siemens-s7-1200", 60), ("siemens-s7-1500", 140)] {
        let n = all
            .iter()
            .filter(|(_, r)| text(r, "plc_family").as_deref() == Some(family))
            .count();
        assert!(n >= least, "{family}: only {n} rows");
    }
    for (file, r) in &all {
        for a in &r.accessories {
            let key = novo_parts::PartKey::new(&a.part.manufacturer, &a.part.order_number);
            assert!(
                ids.contains(&key),
                "{file}: {} names an accessory that is not in the library",
                r.order_number
            );
        }
    }
}

/// Figures checked by hand against the Schneider hardware guides the rows name.
#[test]
fn known_figures_of_the_schneider_library() {
    for (order, channels, key, value) in [
        ("TM241CE24R", "DI14 DQ4 RO6", "supply_voltage_v", 230.0),
        ("TM241CE40T", "DI24 DQ16", "max_modules", 7.0),
        ("TM262M25MESS8T", "DI4 DQ4", "max_ambient_c", 60.0),
        ("TM3DI16", "DI16", "backplane_current_a", 0.034),
        ("TM3DQ16RG", "RO16", "supply_current_a", 0.077),
        ("TM3AQ4", "AQ4", "field_supply_current_a", 0.125),
        ("TM3XHSC202", "DI10 DQ8", "channel_current_a", 0.3),
    ] {
        let r = row(order);
        assert_eq!(
            text(&r, "plc.channels").as_deref(),
            Some(channels),
            "{order}"
        );
        assert_eq!(number(&r, key), Some(value), "{order} {key}");
    }
    assert_eq!(number(&row("TMSES4"), "power_loss_w"), Some(7.85));
    let width = |o: &str| row(o).dimensions.expect("sizes").width_mm;
    assert_eq!(width("TM241C24R"), 150.0);
    assert_eq!(width("TM241C40R"), 190.0);
    assert_eq!(width("TM3DI16"), 23.6);
}

/// Figures checked against the Beckhoff technical data pages the rows name.
#[test]
fn known_figures_of_the_beckhoff_library() {
    for (order, channels, key, value) in [
        ("EL1008", "DI8", "backplane_current_a", 0.09),
        ("EL2008", "DQ8", "channel_current_a", 0.5),
        ("EL2624", "RO4", "backplane_current_a", 0.2),
        ("EL3064", "AI4", "backplane_current_a", 0.13),
        ("EL4134", "AQ4", "max_ambient_c", 60.0),
    ] {
        let r = row(order);
        assert_eq!(
            text(&r, "plc.channels").as_deref(),
            Some(channels),
            "{order}"
        );
        assert_eq!(number(&r, key), Some(value), "{order} {key}");
    }
    let coupler = row("EK1100");
    assert_eq!(number(&coupler, "backplane_output_current_a"), Some(2.0));
    assert_eq!(row("EL7041-0000").dimensions.expect("sizes").width_mm, 27.0);
}

/// Figures checked against the WAGO data sheets the rows name.
#[test]
fn known_figures_of_the_wago_library() {
    for (order, channels, key, value) in [
        ("750-430", "DI8", "backplane_current_a", 0.017),
        ("750-504", "DQ4", "channel_current_a", 0.5),
        ("750-455", "AI4", "backplane_current_a", 0.065),
        ("750-512", "RO2", "channel_current_a", 2.0),
        ("750-559", "AQ4", "backplane_current_a", 0.125),
    ] {
        let r = row(order);
        assert_eq!(
            text(&r, "plc.channels").as_deref(),
            Some(channels),
            "{order}"
        );
        assert_eq!(number(&r, key), Some(value), "{order} {key}");
    }
    let coupler = row("750-354");
    assert_eq!(number(&coupler, "backplane_output_current_a"), Some(0.7));
    assert_eq!(row("750-375").dimensions.expect("sizes").width_mm, 62.0);
}

/// Figures checked against the Phoenix Contact data sheets the rows name.
#[test]
fn known_figures_of_the_phoenix_library() {
    for (order, channels, key, value) in [
        ("2688022", "DI16", "backplane_current_a", 0.12),
        ("2688349", "DQ16", "channel_current_a", 0.5),
        ("2688491", "AI4", "backplane_current_a", 0.15),
    ] {
        let r = row(order);
        assert_eq!(
            text(&r, "plc.channels").as_deref(),
            Some(channels),
            "{order}"
        );
        assert_eq!(number(&r, key), Some(value), "{order} {key}");
    }
    let coupler = row("2701815");
    assert_eq!(number(&coupler, "backplane_output_current_a"), Some(2.0));
}

/// Figures checked against the Rockwell technical data publications the rows name.
#[test]
fn known_figures_of_the_rockwell_library() {
    for (order, channels, key, value) in [
        ("5069-OB8", "DQ8", "channel_current_a", 2.0),
        ("5069-IB16", "DI16", "supply_current_a", 0.075),
        ("1769-IQ16", "DI16", "backplane_current_a", 0.115),
        ("1769-OB16", "DQ16", "power_loss_w", 2.11),
    ] {
        let r = row(order);
        assert_eq!(
            text(&r, "plc.channels").as_deref(),
            Some(channels),
            "{order}"
        );
        assert_eq!(number(&r, key), Some(value), "{order} {key}");
    }
}

/// Figures checked against the Mitsubishi manual and the Omron datasheet the rows name.
#[test]
fn known_figures_of_the_mitsubishi_and_omron_libraries() {
    for (order, channels, key, value) in [
        ("RX40C7", "DI16", "backplane_current_a", 0.11),
        ("RY10R2", "RO16", "backplane_current_a", 0.45),
        ("RY41NT2P", "DQ32", "channel_current_a", 0.2),
        ("NX-ID5342", "DI16", "backplane_power_w", 0.9),
        ("NX-OD3268", "DQ4", "channel_current_a", 2.0),
        ("NX-OC4633", "RO8", "channel_current_a", 2.0),
    ] {
        let r = row(order);
        assert_eq!(
            text(&r, "plc.channels").as_deref(),
            Some(channels),
            "{order}"
        );
        assert_eq!(number(&r, key), Some(value), "{order} {key}");
    }
}
