//! The answers of the crane wizard (`generate.crane_std` parameters) in the shape the crane
//! generator reads: project-wide values, one entry per crane, the nameplate currents of the
//! motors and the external-device rows flattened to numbered keys.
//!
//! ```text
//! { "name": ..., "plant": ..., "supply_v": ..., "layout": "one_project" | "per_crane",
//!   "values": { <module-set parameter>: bool | int | text, ... },
//!   "cranes": [ { "values": { "crane.index": 1 },
//!                 "motors": { "bridge": { "current_fast_a": .., "current_slow_a": .. }, ... } } ] }
//! ```
//!
//! Pure data mapping: no I/O and no knowledge of the generator itself.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

/// Parameters that are not module-set parameters: they steer the mapping itself.
const OWN: [&str; 5] = [
    "profile",
    "name",
    "supply_v",
    "cabinet.size",
    "cabinet.allow_small",
];
const MOTIONS: [&str; 3] = ["bridge", "crab", "hoist"];
const KINDS_WITH_TWO_CRANES: [&str; 3] = ["two_cranes", "tandem", "tandem_addon"];
const TANDEM_KINDS: [&str; 2] = ["tandem", "tandem_addon"];

fn motor_key(param: &str) -> Option<(&str, &str)> {
    let rest = param.strip_prefix("motors.")?;
    let (motion, field) = rest.split_once('.')?;
    (MOTIONS.contains(&motion) && matches!(field, "current_fast_a" | "current_slow_a"))
        .then_some((motion, field))
}

/// Number of cranes the project kind has.
pub fn crane_count(params: &BTreeMap<String, Value>) -> usize {
    let kind = params
        .get("crane.kind")
        .and_then(Value::as_str)
        .unwrap_or("");
    if KINDS_WITH_TWO_CRANES.contains(&kind) {
        2
    } else {
        1
    }
}

/// A project-wide value in the form the generator reads: booleans, text and whole numbers stay
/// as they are; a fractional number (a power in kW) travels as its decimal text, because the
/// generator's values are whole numbers or text. Motor currents are not values: they keep
/// their decimals.
fn plain(v: &Value) -> Value {
    match v.as_f64() {
        Some(x) if v.is_number() && x.fract() != 0.0 => json!(format!("{x}")),
        _ => v.clone(),
    }
}

/// Most external devices one crane carries.
pub const MAX_EXTERNAL_DEVICES: usize = 4;

/// The external devices of one crane as numbered keys: rows for this crane only (`crane` is
/// `both`, or the crane's number), a row with `count` n repeated n times, at most
/// `MAX_EXTERNAL_DEVICES` in all (`ext.dropped` counts the rest), the residual-current choice
/// `auto` settled (30 mA for 32 A and 230 V, none for 16 A and the fixed connections) and a flag
/// `ext.<n>.on_unit.<u>` that the page templates use to file each device under its hoist unit.
fn crane_ext_values(rows: &[Value], crane: usize) -> Map<String, Value> {
    let mine: Vec<&Map<String, Value>> = rows
        .iter()
        .filter_map(Value::as_object)
        .filter(|r| match r.get("crane").and_then(Value::as_str) {
            None | Some("" | "both") => true,
            Some(c) => c == crane.to_string(),
        })
        .collect();
    let mut out = Map::new();
    let mut n = 0usize;
    let mut dropped = 0usize;
    for r in mine {
        let times = r
            .get("count")
            .and_then(Value::as_u64)
            .unwrap_or(1)
            .clamp(1, MAX_EXTERNAL_DEVICES as u64) as usize;
        for _ in 0..times {
            if n == MAX_EXTERNAL_DEVICES {
                dropped += 1;
                continue;
            }
            n += 1;
            for (col, v) in r {
                if col == "count" || col == "crane" {
                    continue;
                }
                out.insert(format!("ext.{n}.{col}"), plain(v));
            }
            let kind = r.get("kind").and_then(Value::as_str).unwrap_or("16a");
            if r.get("rcd").and_then(Value::as_str).unwrap_or("auto") == "auto" {
                let rcd = if matches!(kind, "32a" | "230v") {
                    "30ma"
                } else {
                    "none"
                };
                out.insert(format!("ext.{n}.rcd"), json!(rcd));
            }
            let unit = r.get("unit").and_then(Value::as_u64).unwrap_or(1).max(1);
            out.insert(format!("ext.{n}.on_unit.{unit}"), json!(true));
        }
    }
    out.insert("ext.count".into(), json!(n));
    out.insert("ext.dropped".into(), json!(dropped));
    out
}

/// The generator's answers for these wizard parameters (every parameter present, as
/// `Wizard::params` gives them). Fractional numbers in `values` are decimal text (see `plain`).
pub fn crane_answers(params: &BTreeMap<String, Value>) -> Value {
    let kind = params
        .get("crane.kind")
        .and_then(Value::as_str)
        .unwrap_or("single");
    let tandem = TANDEM_KINDS.contains(&kind);
    let mut values = Map::new();
    let mut motors: BTreeMap<&str, Map<String, Value>> = BTreeMap::new();
    for (k, v) in params {
        // A key that starts with `_` is the window's own (picked parts, estimated fields).
        if OWN.contains(&k.as_str()) || k == "ext.rows" || k.starts_with('_') {
            continue;
        }
        // Tables of input data: `<base>_rows` becomes `<base>_count` and `<base>.<n>.<column>`.
        if let (Some(base), Some(rows)) = (k.strip_suffix("_rows"), v.as_array()) {
            values.insert(format!("{base}_count"), json!(rows.len()));
            if k == "safety.cable_rows" {
                // One page per field cable: the cables the rows name.
                let cables: std::collections::BTreeSet<&str> = rows
                    .iter()
                    .filter_map(|r| r.get("cable").and_then(Value::as_str))
                    .map(str::trim)
                    .filter(|c| !c.is_empty())
                    .collect();
                values.insert("devices.count".into(), json!(cables.len()));
            }
            for (i, row) in rows.iter().enumerate() {
                for (col, x) in row.as_object().into_iter().flatten() {
                    values.insert(format!("{base}.{}.{col}", i + 1), plain(x));
                }
            }
            continue;
        }
        if let Some((motion, field)) = motor_key(k) {
            // 0 means "not given": the generator gets the key only for a real current.
            if v.as_f64().is_some_and(|x| x > 0.0) {
                motors
                    .entry(motion)
                    .or_default()
                    .insert(field.to_owned(), v.clone());
            }
            continue;
        }
        values.insert(k.clone(), plain(v));
    }
    values.insert("tandem.active".into(), json!(tandem));
    // `stages.any` is derived here (the module sets name it "derived by the wizard"): the limit pages
    // hand their command on to a stage (the sensor PLC, the tandem interface) instead of straight to the
    // control. Nothing derived it before, so a crane with a PLC or a tandem pair drew its limit pages
    // without the stage ends the PLC and tandem pages connect to.
    let plc = values
        .get("plc.sensors")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    values.insert("stages.any".into(), json!(tandem || plc));
    // Rows of external devices, flattened to ext.<n>.<column> with n from 1.
    let rows = params
        .get("ext.rows")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    values.insert("ext.count".into(), json!(rows.len()));
    for (i, row) in rows.iter().enumerate() {
        if let Some(cols) = row.as_object() {
            for (col, v) in cols {
                values.insert(format!("ext.{}.{col}", i + 1), plain(v));
            }
        }
    }
    let text = |k: &str| params.get(k).and_then(Value::as_str).unwrap_or("");
    let layout = if tandem && text("tandem.project_split") == "one_project_per_crane" {
        "per_crane"
    } else {
        "one_project"
    };
    let cranes: Vec<Value> = (1..=crane_count(params))
        .map(|n| {
            let mut values = crane_ext_values(&rows, n);
            values.insert("crane.index".into(), json!(n));
            json!({
                "values": values,
                "motors": motors,
            })
        })
        .collect();
    let mut out = json!({
        "layout": layout,
        "supply_v": params.get("supply_v").cloned().unwrap_or(json!(400)),
        "values": values,
        "cranes": cranes,
    });
    if !text("name").trim().is_empty() {
        out["name"] = json!(text("name").trim());
    }
    // An own choice of standard cabinet; "auto" (or nothing) leaves the size to the fit.
    let size = text("cabinet.size").trim();
    if !size.is_empty() && size != "auto" {
        out["cabinet_size"] = json!(size);
        if params.get("cabinet.allow_small").and_then(Value::as_bool) == Some(true) {
            out["cabinet_allow_small"] = json!(true);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> BTreeMap<String, Value> {
        [
            ("crane.kind", json!("single")),
            ("supply_v", json!(400.0)),
            ("name", json!("")),
            ("profile", json!("")),
            ("drive.bridge.kind", json!("2speed")),
            ("motors.bridge.count", json!(2)),
            ("motors.bridge.current_fast_a", json!(12.5)),
            ("motors.bridge.current_slow_a", json!(0.0)),
            ("motors.hoist.current_fast_a", json!(30.0)),
            ("motors.hoist.current_slow_a", json!(9.0)),
            ("ext.rows", json!([])),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v))
        .collect()
    }

    #[test]
    fn tables_of_input_data_are_counted_and_flattened() {
        let mut p = base();
        p.insert(
            "extension.undrawn_rows".into(),
            json!([{ "part": "K1", "kind": "relay", "connects_to": "anti-collision" }]),
        );
        p.insert("extension.links_rows".into(), json!([]));
        p.insert(
            "addon.existing_rows".into(),
            json!([{ "item": "control voltage", "value": "48 V", "where": "p2" }]),
        );
        let v = crane_answers(&p)["values"].clone();
        assert_eq!(v["extension.undrawn_count"], json!(1));
        assert_eq!(v["extension.undrawn.1.part"], json!("K1"));
        assert_eq!(v["extension.links_count"], json!(0));
        assert_eq!(v["addon.existing_count"], json!(1));
        assert_eq!(v["addon.existing.1.where"], json!("p2"));
        assert!(v.get("extension.undrawn_rows").is_none());
        p.insert(
            "safety.cable_rows".into(),
            json!([{ "cable": "W1" }, { "cable": "W1" }, { "cable": "W2" }, { "cable": " " }]),
        );
        assert_eq!(crane_answers(&p)["values"]["devices.count"], json!(2));
    }

    #[test]
    fn fractional_values_travel_as_decimal_text_and_currents_keep_decimals() {
        let mut p = base();
        p.insert("lighting.power_kw".into(), json!(1.2));
        p.insert(
            "ext.rows".into(),
            json!([{ "kind": "230v", "power_kw": 0.75, "unit": 1 }]),
        );
        let a = crane_answers(&p);
        assert_eq!(a["values"]["lighting.power_kw"], json!("1.2"));
        assert_eq!(a["values"]["ext.1.power_kw"], json!("0.75"));
        assert_eq!(a["values"]["ext.1.unit"], json!(1));
        assert_eq!(
            a["cranes"][0]["motors"]["bridge"]["current_fast_a"],
            json!(12.5)
        );
    }

    #[test]
    fn motor_currents_go_to_the_cranes_and_zero_means_not_given() {
        let a = crane_answers(&base());
        let m = &a["cranes"][0]["motors"];
        assert_eq!(m["bridge"], json!({ "current_fast_a": 12.5 }));
        assert_eq!(
            m["hoist"],
            json!({ "current_fast_a": 30.0, "current_slow_a": 9.0 })
        );
        assert!(m.get("crab").is_none());
        assert!(a["values"].get("motors.bridge.current_fast_a").is_none());
        assert_eq!(a["values"]["motors.bridge.count"], json!(2));
        assert_eq!(a["cranes"][0]["values"]["crane.index"], json!(1));
    }

    #[test]
    fn the_steering_parameters_do_not_become_values() {
        let a = crane_answers(&base());
        for k in ["profile", "name", "supply_v", "ext.rows"] {
            assert!(a["values"].get(k).is_none(), "{k}");
        }
        assert_eq!(a["supply_v"], json!(400.0));
        assert!(
            a.get("name").is_none(),
            "an empty name is left to the generator"
        );
    }

    #[test]
    fn two_cranes_and_tandem_make_two_entries_numbered_from_one() {
        for (kind, n) in [
            ("two_cranes", 2),
            ("tandem", 2),
            ("tandem_addon", 2),
            ("single", 1),
            ("slewing", 1),
        ] {
            let mut p = base();
            p.insert("crane.kind".into(), json!(kind));
            let a = crane_answers(&p);
            let cranes = a["cranes"].as_array().unwrap();
            assert_eq!(cranes.len(), n, "{kind}");
            for (i, c) in cranes.iter().enumerate() {
                assert_eq!(c["values"]["crane.index"], json!(i + 1));
            }
        }
    }

    #[test]
    fn tandem_is_active_only_for_tandem_kinds_and_the_split_follows_the_choice() {
        let mut p = base();
        p.insert("crane.kind".into(), json!("tandem"));
        p.insert(
            "tandem.project_split".into(),
            json!("one_project_per_crane"),
        );
        let a = crane_answers(&p);
        assert_eq!(a["values"]["tandem.active"], json!(true));
        assert_eq!(a["layout"], json!("per_crane"));
        p.insert(
            "tandem.project_split".into(),
            json!("both_cranes_one_project"),
        );
        assert_eq!(crane_answers(&p)["layout"], json!("one_project"));
        // A stale split answer of another kind never splits the project.
        p.insert("crane.kind".into(), json!("two_cranes"));
        p.insert(
            "tandem.project_split".into(),
            json!("one_project_per_crane"),
        );
        let a = crane_answers(&p);
        assert_eq!(a["layout"], json!("one_project"));
        assert_eq!(a["values"]["tandem.active"], json!(false));
    }

    #[test]
    fn external_device_rows_are_flattened_to_numbered_keys() {
        let mut p = base();
        p.insert(
            "ext.rows".into(),
            json!([
                { "kind": "16a", "power_kw": 1.5, "feed": "before_main", "unit": 1, "panel": "crane", "rcd": "auto" },
                { "kind": "230v", "power_kw": 0.5, "feed": "after_main", "unit": 2, "panel": "crab", "rcd": "30ma" },
            ]),
        );
        let v = crane_answers(&p)["values"].clone();
        assert_eq!(v["ext.count"], json!(2));
        assert_eq!(v["ext.1.kind"], json!("16a"));
        assert_eq!(v["ext.2.power_kw"], json!("0.5"));
        assert_eq!(v["ext.2.panel"], json!("crab"));
        assert!(v.get("ext.3.kind").is_none());
    }

    #[test]
    fn each_crane_gets_its_own_devices_counted_and_settled() {
        let mut p = base();
        p.insert("crane.kind".into(), json!("two_cranes"));
        p.insert(
            "ext.rows".into(),
            json!([
                { "kind": "16a", "power_kw": 1.0, "unit": 1, "crane": "both", "count": 2, "rcd": "auto" },
                { "kind": "grab", "power_kw": 7.5, "unit": 2, "crane": "2", "rcd": "auto" },
                { "kind": "32a", "power_kw": 5.5, "unit": 1, "crane": "1", "rcd": "auto" },
            ]),
        );
        let a = crane_answers(&p);
        let (c1, c2) = (&a["cranes"][0]["values"], &a["cranes"][1]["values"]);
        // Crane 1: the 16 A row twice, then the 32 A row.
        assert_eq!(c1["ext.count"], json!(3));
        assert_eq!(c1["ext.1.kind"], json!("16a"));
        assert_eq!(c1["ext.2.kind"], json!("16a"));
        assert_eq!(c1["ext.3.kind"], json!("32a"));
        // `auto` settles to the residual-current rule of the kind.
        assert_eq!(c1["ext.1.rcd"], json!("none"));
        assert_eq!(c1["ext.3.rcd"], json!("30ma"));
        assert_eq!(c1["ext.1.on_unit.1"], json!(true));
        assert!(c1.get("ext.1.on_unit.2").is_none());
        // Crane 2: the 16 A row twice, then the grab reel on unit 2.
        assert_eq!(c2["ext.count"], json!(3));
        assert_eq!(c2["ext.3.kind"], json!("grab"));
        assert_eq!(c2["ext.3.on_unit.2"], json!(true));
        assert_eq!(c2["ext.3.power_kw"], json!("7.5"));
        assert!(c1.get("ext.1.count").is_none() && c1.get("ext.1.crane").is_none());
    }

    #[test]
    fn a_crane_carries_at_most_four_devices_and_counts_the_rest() {
        let mut p = base();
        p.insert(
            "ext.rows".into(),
            json!([
                { "kind": "16a", "power_kw": 1.0, "unit": 1, "count": 3 },
                { "kind": "fixed", "power_kw": 2.0, "unit": 1, "count": 3 },
            ]),
        );
        let v = crane_answers(&p)["cranes"][0]["values"].clone();
        assert_eq!(v["ext.count"], json!(4));
        assert_eq!(v["ext.dropped"], json!(2));
        assert_eq!(v["ext.4.kind"], json!("fixed"));
        assert!(v.get("ext.5.kind").is_none());
        // No rows: an explicit zero, so a crane never inherits another crane's devices.
        let v = crane_answers(&base())["cranes"][0]["values"].clone();
        assert_eq!(v["ext.count"], json!(0));
    }

    #[test]
    fn an_own_cabinet_choice_travels_and_auto_does_not() {
        let mut p = base();
        p.insert("cabinet.size".into(), json!("auto"));
        assert!(crane_answers(&p).get("cabinet_size").is_none());
        p.insert("cabinet.size".into(), json!("Steel 600 x 800 x 250"));
        p.insert("cabinet.allow_small".into(), json!(true));
        let a = crane_answers(&p);
        assert_eq!(a["cabinet_size"], json!("Steel 600 x 800 x 250"));
        assert_eq!(a["cabinet_allow_small"], json!(true));
        assert!(a["values"].get("cabinet.size").is_none());
    }

    #[test]
    fn a_name_is_passed_trimmed() {
        let mut p = base();
        p.insert("name".into(), json!("  Hall 3  "));
        assert_eq!(crane_answers(&p)["name"], json!("Hall 3"));
    }

    #[test]
    fn the_windows_own_keys_are_not_answers() {
        let params: BTreeMap<String, Value> = [("_estimates".to_owned(), json!({"a": "b"}))].into();
        assert!(!crane_answers(&params).to_string().contains("_estimates"));
    }
}
