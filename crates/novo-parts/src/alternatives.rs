//! What can stand in for a part that is out of stock or no longer made: the successor the
//! maker names, the listed alternatives, and catalog parts that state the same technical data.
//! A match by data is a suggestion to check, not a promise: what the data does not say is never
//! counted as equal.

use novo_core::Value;

use crate::catalog::{Catalog, CatalogPart, PartKey};
use crate::schema::{Lifecycle, PartRef};
use crate::sheet::property_label;

/// Data that may differ without the part doing another job.
const INFORMATION: &[&str] = &[
    "power_loss_w",
    "power_loss_w_per_m",
    "mounting",
    "clearance_above_mm",
    "clearance_below_mm",
    "clearance_left_mm",
    "clearance_right_mm",
    "efficiency_percent",
    "mass_kg",
    "outer_diameter_mm",
];
/// Data where a stand-in may state more, never less.
const AT_LEAST: &[&str] = &["breaking_capacity_ka", "max_ambient_c"];

/// Why a part is offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    /// The data names it as the replacement.
    Successor,
    /// The data lists it as an alternative.
    Listed,
    /// Its stated values are the same.
    SameData,
}

impl Why {
    pub fn words(self) -> &'static str {
        match self {
            Why::Successor => "Named as the replacement",
            Why::Listed => "Listed as an alternative",
            Why::SameData => "Same values where they decide the job",
        }
    }
}

/// One part that can stand in.
#[derive(Debug, Clone)]
pub struct StandIn<'c> {
    pub part: &'c CatalogPart,
    pub why: Why,
    /// What differs or is unknown, in words. Empty when nothing does.
    pub notes: Vec<String>,
}

fn same_ref(part: &CatalogPart, r: &PartRef) -> bool {
    PartKey::new(&part.manufacturer, &part.order_number)
        == PartKey::new(&r.manufacturer, &r.order_number)
}

fn label(key: &str) -> String {
    let (name, unit) = property_label(key);
    match unit {
        Some(unit) => format!("{name} ({unit})"),
        None => name,
    }
}

fn number(value: &Value) -> Option<f64> {
    value.to_string().replace(',', ".").trim().parse().ok()
}

/// What `candidate` lacks or changes against `original`. The second value is false when a
/// value that decides the job is missing or different.
fn differences(original: &CatalogPart, candidate: &CatalogPart) -> (Vec<String>, bool) {
    let mut notes = Vec::new();
    let mut fits = true;
    for (key, value) in &original.data {
        let information = INFORMATION.contains(&key.as_str());
        let Some(other) = candidate.data.get(key) else {
            if !information {
                notes.push(format!("No {} stated", label(key)));
                fits = false;
            }
            continue;
        };
        // 16 and 16.0 are the same value.
        if other == value || number(value).is_some_and(|a| number(other) == Some(a)) {
            continue;
        }
        let more = AT_LEAST.contains(&key.as_str())
            && matches!((number(value), number(other)), (Some(a), Some(b)) if b >= a);
        notes.push(format!("{}: {} instead of {}", label(key), other, value));
        fits &= information || more;
    }
    // A value only the candidate states is unknown on the old part, never equal: a bus cable
    // that states no cores is not matched by a control cable that does.
    for (key, value) in &candidate.data {
        if original.data.contains_key(key) || INFORMATION.contains(&key.as_str()) {
            continue;
        }
        notes.push(format!(
            "The old part does not state {}; this one: {value}",
            label(key)
        ));
        fits &= AT_LEAST.contains(&key.as_str());
    }
    match (original.dimensions, candidate.dimensions) {
        (Some(a), Some(b)) if a != b => notes.push(format!(
            "Size {} x {} x {} mm instead of {} x {} x {} mm",
            b.width_mm, b.height_mm, b.depth_mm, a.width_mm, a.height_mm, a.depth_mm
        )),
        (Some(_), None) => notes.push("No size stated".to_owned()),
        _ => {}
    }
    match candidate.lifecycle {
        Lifecycle::PhasingOut => notes.push("Is being phased out".to_owned()),
        Lifecycle::Discontinued => notes.push("Is no longer made".to_owned()),
        _ => {}
    }
    (notes, fits)
}

/// What a PLC module's channels are, read from its words: the data states how many, not
/// which way. `(inputs, outputs, analog)`.
fn io_kind(part: &CatalogPart) -> (bool, bool, bool) {
    let text = format!("{} {}", part.description, part.type_number).to_lowercase();
    let has = |word: &str| {
        text.split(|c: char| !c.is_alphanumeric())
            .any(|w| w.strip_suffix('s').unwrap_or(w) == word)
    };
    (
        has("input") || has("di") || has("ai"),
        has("output") || has("do") || has("dq") || has("ao") || has("aq"),
        has("analog") || has("analogue") || has("ai") || has("ao") || has("aq"),
    )
}

/// Words of a description that change the job however equal the numbers are: what a conductor
/// or a device protects, its colour, how it trips and what it speaks.
const DECIDING_WORDS: &[&str] = &[
    "pe",
    "n",
    "protective",
    "earth",
    "ground",
    "neutral",
    "emergency",
    "safety",
    "residual",
    "gray",
    "grey",
    "blue",
    "green",
    "yellow",
    "red",
    "black",
    "white",
    "orange",
    "profibus",
    "profinet",
    "canopen",
    "ethercat",
    "devicenet",
    "modbus",
    "siren",
    "horn",
    "flash",
    "beacon",
    "buzzer",
    "fuse",
    "disconnect",
    "no",
    "nc",
];

/// The words that decide the job, a trip curve (C16), a thread or gland size (M12, PG11) and a
/// "type" letter: two parts must say the same ones.
fn marks(part: &CatalogPart) -> std::collections::BTreeSet<String> {
    let mut words: Vec<String> = part
        .description
        .replace(&part.order_number, " ")
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect();
    // "Type A" and "type AC" residual current devices: the letters after "type" decide.
    for i in 1..words.len() {
        if words[i - 1] == "type" {
            words[i] = format!("type {}", words[i]);
        }
    }
    words
        .into_iter()
        .filter(|w| w.starts_with("type ") || is_size(w) || DECIDING_WORDS.contains(&w.as_str()))
        .collect()
}

/// A trip curve with its current (B16, C6) or a thread size (M12, PG11).
fn is_size(word: &str) -> bool {
    ["pg", "b", "c", "d", "k", "z", "m"].iter().any(|start| {
        word.strip_prefix(start)
            .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
    })
}

/// Whether the data says enough for a part to be offered as equal. It does not when the part's
/// function is not stated or one value alone decides: an earth terminal and a plain one both
/// state only a cross section. A PLC module needs the same direction and kind of channels, and
/// an overload relay is never matched by data, because it has to plug onto its contactor.
fn may_match_by_data(original: &CatalogPart, candidate: &CatalogPart) -> bool {
    let decides = original
        .data
        .keys()
        .filter(|k| !INFORMATION.contains(&k.as_str()))
        .count();
    if original.function.trim().is_empty() || decides < 2 || marks(original) != marks(candidate) {
        return false;
    }
    let words = format!("{} {}", original.function, original.description).to_lowercase();
    if words.contains("overload relay") {
        return false;
    }
    if original.function == "plc io module" {
        let kind = io_kind(original);
        return (kind.0 || kind.1) && kind == io_kind(candidate);
    }
    true
}

/// Whether two parts do the same kind of job.
fn same_job(a: &CatalogPart, b: &CatalogPart) -> bool {
    a.function == b.function && a.letter_codes.first() == b.letter_codes.first()
}

/// The stand-ins for `original`: the successor first, then listed alternatives, then parts with
/// the same data (the same maker first, then the lowest list price), at most `limit`.
pub fn stand_ins<'c>(
    catalog: &'c Catalog,
    original: &CatalogPart,
    limit: usize,
) -> Vec<StandIn<'c>> {
    let own = PartKey::new(&original.manufacturer, &original.order_number);
    let mut out: Vec<StandIn<'c>> = catalog
        .parts()
        .iter()
        .filter(|p| PartKey::new(&p.manufacturer, &p.order_number) != own)
        .filter_map(|part| {
            let why = if original
                .replaced_by
                .as_ref()
                .is_some_and(|r| same_ref(part, r))
            {
                Why::Successor
            } else if original.alternatives.iter().any(|r| same_ref(part, r)) {
                Why::Listed
            } else {
                Why::SameData
            };
            let (notes, fits) = differences(original, part);
            let by_data = fits
                && same_job(original, part)
                && may_match_by_data(original, part)
                && part.lifecycle != Lifecycle::Discontinued;
            (why != Why::SameData || by_data).then_some(StandIn { part, why, notes })
        })
        .collect();
    out.sort_by(|a, b| {
        // Per piece, and another currency after the old part's: the amounts do not compare.
        let currency = original.price.as_ref().map(|p| p.currency.clone());
        let price = |s: &StandIn<'_>| {
            s.part.price.as_ref().map_or((true, f64::MAX), |p| {
                (
                    currency.as_ref().is_some_and(|c| *c != p.currency),
                    p.each(),
                )
            })
        };
        (a.why, a.part.manufacturer != original.manufacturer)
            .cmp(&(b.why, b.part.manufacturer != original.manufacturer))
            .then_with(|| price(a).0.cmp(&price(b).0))
            .then_with(|| price(a).1.total_cmp(&price(b).1))
            .then_with(|| a.part.order_number.cmp(&b.part.order_number))
    });
    out.truncate(limit);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(order: &str, data: &[(&str, i64)]) -> CatalogPart {
        let mut p: CatalogPart = serde_json::from_value(serde_json::json!({
            "manufacturer": "Acme", "order_number": order,
            "function": "mcb", "letter_codes": ["F"],
        }))
        .unwrap();
        for (k, v) in data {
            p.data.insert((*k).to_owned(), Value::Int(*v));
        }
        p
    }

    #[test]
    fn successor_comes_first_and_data_matches_must_not_be_weaker() {
        let base = [("rated_current_a", 16), ("breaking_capacity_ka", 6)];
        let mut old = part("old", &base);
        old.lifecycle = Lifecycle::Discontinued;
        old.replaced_by = Some(PartRef {
            manufacturer: "Acme".to_owned(),
            order_number: "new".to_owned(),
        });
        let mut catalog = Catalog::new();
        for p in [
            old.clone(),
            part("new", &[("rated_current_a", 20)]),
            part("same", &base),
            part(
                "stronger",
                &[("rated_current_a", 16), ("breaking_capacity_ka", 10)],
            ),
            part(
                "weaker",
                &[("rated_current_a", 16), ("breaking_capacity_ka", 3)],
            ),
            part(
                "bigger",
                &[("rated_current_a", 32), ("breaking_capacity_ka", 6)],
            ),
            part("silent", &[("rated_current_a", 16)]),
        ] {
            catalog.upsert(p);
        }
        let found = stand_ins(&catalog, &old, 10);
        let names: Vec<_> = found.iter().map(|s| s.part.order_number.as_str()).collect();
        assert_eq!(names, ["new", "same", "stronger"]);
        assert_eq!(found[0].why, Why::Successor);
        assert!(
            found[0]
                .notes
                .iter()
                .any(|n| n.contains("20 instead of 16")),
            "{:?}",
            found[0].notes
        );
        assert!(found[1].notes.is_empty());
    }

    #[test]
    fn a_value_only_the_candidate_states_is_not_counted_as_equal() {
        let old = part("bus", &[("shielded", 1), ("poles", 2)]);
        let mut catalog = Catalog::new();
        catalog.upsert(old.clone());
        catalog.upsert(part(
            "control",
            &[("shielded", 1), ("poles", 2), ("cores", 4)],
        ));
        assert!(stand_ins(&catalog, &old, 10).is_empty());
    }

    #[test]
    fn an_input_card_is_not_offered_for_an_output_card() {
        let catalog = Catalog::starter();
        let find = |order: &str| {
            catalog
                .parts()
                .iter()
                .find(|p| p.order_number == order)
                .unwrap()
        };
        for (old, other) in [
            ("GEN-PLC-DI16", "GEN-PLC-DO16"),
            ("GEN-PLC-DO16", "GEN-PLC-DI16"),
        ] {
            let found = stand_ins(&catalog, find(old), 50);
            assert!(found.iter().all(|s| s.part.order_number != other), "{old}");
        }
    }

    #[test]
    fn an_overload_relay_is_not_offered_by_data_alone() {
        let catalog = Catalog::starter();
        let old = catalog
            .parts()
            .iter()
            .find(|p| p.order_number == "LRD14")
            .unwrap();
        assert!(
            stand_ins(&catalog, old, 50)
                .iter()
                .all(|s| s.why != Why::SameData)
        );
    }

    #[test]
    fn nothing_shipped_is_offered_by_data_across_jobs() {
        let mut catalog = Catalog::starter();
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../addons");
        for pack in std::fs::read_dir(root).unwrap() {
            let parts = pack.unwrap().path().join("pack/data/parts");
            for file in std::fs::read_dir(parts).into_iter().flatten() {
                let file = file.unwrap().path();
                if !file.to_string_lossy().ends_with(".parts.toml") {
                    continue;
                }
                let text = std::fs::read_to_string(file).unwrap();
                for part in crate::parse_parts_file(&text).unwrap() {
                    catalog.upsert(part);
                }
            }
        }
        let by_order = |order: &str| {
            catalog
                .parts()
                .iter()
                .find(|p| p.order_number == order)
                .unwrap()
        };
        // An earth terminal, a plain one, and a sensor with another thread.
        for order in ["2002-1207", "2002-1201", "1010000000", "IFS298"] {
            let found = stand_ins(&catalog, by_order(order), 50);
            assert!(found.iter().all(|s| s.why != Why::SameData), "{order}");
        }
        for old in catalog.parts().iter().filter(|p| !p.function.is_empty()) {
            for s in stand_ins(&catalog, old, 50) {
                if s.why == Why::SameData {
                    assert_eq!(marks(old), marks(s.part), "{}", old.order_number);
                }
            }
        }
    }

    #[test]
    fn a_part_with_no_data_is_only_offered_what_is_listed() {
        let old = part("old", &[]);
        let mut catalog = Catalog::new();
        catalog.upsert(old.clone());
        catalog.upsert(part("other", &[]));
        assert!(stand_ins(&catalog, &old, 10).is_empty());
    }
}
