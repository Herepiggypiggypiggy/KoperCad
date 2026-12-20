//! The assembly record in the project's properties (`assembly.*`), written
//! through the project info so one edit is one undo step.

use novo_core::{Project, Value};

use super::ratings::{self, Ratings};
use super::verification::Record;

pub const DESIGN_PREFIX: &str = "assembly.design.";
pub const ROUTINE_PREFIX: &str = "assembly.routine.";

fn text(project: &Project, key: &str) -> Option<String> {
    match project.info().properties.get(key)? {
        Value::Text(t) if !t.trim().is_empty() => Some(t.clone()),
        Value::Int(i) => Some(i.to_string()),
        Value::Float(f) => Some(f.to_string()),
        _ => None,
    }
}

/// The ratings entered in the project.
pub fn read_ratings(project: &Project) -> Ratings {
    let mut r = Ratings::default();
    for f in ratings::FIELDS {
        if let Some(t) = text(project, &ratings::key_of(f)) {
            r.set(f.key, &t);
        }
    }
    r
}

/// The design verification record of an item.
pub fn read_design(project: &Project, item: &str) -> Option<Record> {
    Record::from_text(&text(project, &format!("{DESIGN_PREFIX}{item}"))?)
}

/// The routine record of an item for a unit (its serial number).
pub fn read_routine(project: &Project, unit: &str, item: &str) -> Option<Record> {
    Record::from_text(&text(project, &routine_key(unit, item))?)
}

pub fn routine_key(unit: &str, item: &str) -> String {
    format!("{ROUTINE_PREFIX}{}.{item}", unit.trim().replace('.', "_"))
}

/// The units that have a routine record, sorted.
pub fn routine_units(project: &Project) -> Vec<String> {
    let mut units: Vec<String> = project
        .info()
        .properties
        .keys()
        .filter_map(|k| k.strip_prefix(ROUTINE_PREFIX))
        .filter_map(|rest| rest.rsplit_once('.').map(|(u, _)| u.to_string()))
        .collect();
    units.sort_by(|a, b| novo_core::natural_cmp(a, b));
    units.dedup();
    units
}

/// The value to store for a record, `None` removes it.
pub fn record_value(record: Option<&Record>) -> Option<Value> {
    record.map(|r| Value::Text(r.to_text()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_keep_unit_and_item_apart() {
        assert_eq!(routine_key("A.1 ", "ip"), "assembly.routine.A_1.ip");
    }
}
