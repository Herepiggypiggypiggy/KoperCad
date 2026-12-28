//! The numeric limits of the rules that a project may replace with its own
//! value, each with the clause it belongs to and the reason the engineer gave.
//! The value is the project property `standards.<set>.<name>`; the reason is
//! the same key with `.reason`.

use novo_core::{Project, Value};

use super::{StandardSet, keys, shared};
use crate::calc::drop::DEFAULT_MACHINE_LIMIT_PERCENT;

/// One limit a project may change.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Threshold {
    pub set: StandardSet,
    pub rule_id: &'static str,
    pub name: &'static str,
    pub label: &'static str,
    pub unit: &'static str,
    /// The built-in value.
    pub default: f64,
}

/// A limit the project has replaced.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub threshold: Threshold,
    pub value: f64,
    /// What the engineer wrote; empty when the value was not set with one.
    pub reason: String,
}

impl Change {
    /// The sentence the report prints.
    pub fn sentence(&self) -> String {
        let t = self.threshold;
        let reason = if self.reason.is_empty() {
            "no reason given"
        } else {
            self.reason.as_str()
        };
        format!(
            "Limit changed by this project (clause {}): {} is {} {} instead of {} {}. Reason: {reason}.",
            super::rule(t.rule_id).map_or("", |r| r.clause),
            t.label,
            crate::calc::num(self.value),
            t.unit,
            crate::calc::num(t.default),
            t.unit,
        )
    }
}

/// The project property that holds the value of a limit.
pub fn value_key(set: StandardSet, name: &str) -> String {
    format!("{}{}.{name}", keys::OVERRIDE_PREFIX, set.id())
}

/// The project property that holds the reason for it.
pub fn reason_key(set: StandardSet, name: &str) -> String {
    format!("{}.reason", value_key(set, name))
}

/// The limits of one standard, with the values it uses for this project.
pub fn of(project: &Project, set: StandardSet) -> Vec<Threshold> {
    let t = |rule_id, name, label, unit, default| Threshold {
        set,
        rule_id,
        name,
        label,
        unit,
        default,
    };
    // 9.1.2 prefers 277 V at 60 Hz and 230 V at 50 Hz.
    let sixty = matches!(
        project.info().properties.get(keys::FREQUENCY_HZ),
        Some(Value::Float(f)) if *f > 55.0
    ) || matches!(
        project.info().properties.get(keys::FREQUENCY_HZ),
        Some(Value::Int(f)) if *f > 55
    );
    match set {
        StandardSet::Iec60204 => {
            const SECTION: &str = "iec60204.min-section";
            const VOLTAGE: &str = "iec60204.control-voltage";
            vec![
                t(
                    "iec60204.voltage-drop",
                    "max_drop_pct",
                    "largest voltage drop",
                    "%",
                    DEFAULT_MACHINE_LIMIT_PERCENT,
                ),
                t(
                    SECTION,
                    "min_mm2_power_inside",
                    "smallest power conductor inside an enclosure",
                    "mm²",
                    shared::MIN_POWER_INSIDE_MM2,
                ),
                t(
                    SECTION,
                    "min_mm2_power_outside",
                    "smallest power conductor outside an enclosure",
                    "mm²",
                    shared::MIN_POWER_OUTSIDE_MM2,
                ),
                t(
                    SECTION,
                    "min_mm2_power_multicore",
                    "smallest power core in a cable",
                    "mm²",
                    shared::MIN_POWER_MULTICORE_MM2,
                ),
                t(
                    SECTION,
                    "min_mm2_control_inside",
                    "smallest control conductor inside an enclosure",
                    "mm²",
                    shared::MIN_CONTROL_INSIDE_MM2,
                ),
                t(
                    SECTION,
                    "min_mm2_control_outside",
                    "smallest control conductor outside an enclosure",
                    "mm²",
                    shared::MIN_CONTROL_OUTSIDE_MM2,
                ),
                t(
                    SECTION,
                    "min_mm2_control_multicore",
                    "smallest control core in a cable",
                    "mm²",
                    shared::MIN_CONTROL_MULTICORE_MM2,
                ),
                t(
                    VOLTAGE,
                    "max_control_ac_v",
                    "highest ac control voltage",
                    "V",
                    if sixty { 277.0 } else { 230.0 },
                ),
                t(
                    VOLTAGE,
                    "max_control_dc_v",
                    "highest dc control voltage",
                    "V",
                    220.0,
                ),
            ]
        }
        StandardSet::Nfpa79 => vec![
            t(
                "nfpa79.control-voltage",
                "max_control_ac_v",
                "highest ac control voltage",
                "V",
                120.0,
            ),
            t(
                "nfpa79.conductor-ampacity",
                "terminal_temp_c",
                "terminal temperature rating",
                "°C",
                60.0,
            ),
        ],
        StandardSet::Ul508a => vec![t(
            "ul508a.conductor-ampacity",
            "terminal_temp_c",
            "terminal temperature rating",
            "°C",
            60.0,
        )],
    }
}

/// What the project changed for one standard.
pub fn changes(project: &Project, set: StandardSet) -> Vec<Change> {
    let props = &project.info().properties;
    of(project, set)
        .into_iter()
        .filter_map(|threshold| {
            let value = match props.get(&value_key(set, threshold.name))? {
                Value::Float(f) => *f,
                Value::Int(i) => *i as f64,
                _ => return None,
            };
            let reason = match props.get(&reason_key(set, threshold.name)) {
                Some(Value::Text(t)) => t.trim().trim_end_matches('.').to_owned(),
                _ => String::new(),
            };
            Some(Change {
                threshold,
                value,
                reason,
            })
        })
        .collect()
}

/// Every replaced value of a standard in words, limits first; a value with no
/// entry above (a colour table, a part's default rating) is named plainly.
pub fn sentences(project: &Project, set: StandardSet) -> Vec<String> {
    let changes = changes(project, set);
    let mut out: Vec<String> = changes.iter().map(Change::sentence).collect();
    let prefix = format!("{}{}.", keys::OVERRIDE_PREFIX, set.id());
    for key in super::provenance::overrides(project, set) {
        let name = key.trim_start_matches(&prefix);
        if name.ends_with(".reason") || changes.iter().any(|c| c.threshold.name == name) {
            continue;
        }
        out.push(format!(
            "This project replaces the built-in {}.",
            name.replace(['_', '.'], " ")
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::standards::set_info_property;

    #[test]
    fn a_changed_limit_is_stated_in_words_with_its_clause_and_reason() {
        let mut doc = novo_core::Document::new(Project::new("x"));
        doc.transact("Limit", |tx| {
            let set = StandardSet::Iec60204;
            set_info_property(tx, &value_key(set, "max_drop_pct"), Some(Value::Float(3.0)))?;
            set_info_property(
                tx,
                &reason_key(set, "max_drop_pct"),
                Some(Value::Text("Customer specification 4.2.".into())),
            )
        })
        .unwrap();
        let project = doc.project();
        assert_eq!(
            sentences(project, StandardSet::Iec60204),
            vec![
                "Limit changed by this project (clause 12.5): largest voltage drop is 3 % instead of 5 %. Reason: Customer specification 4.2."
            ]
        );
    }
}
