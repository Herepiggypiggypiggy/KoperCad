//! Parts side by side: one row per value any of them states, in a fixed
//! order, with the rows that differ marked. A part that says nothing about a
//! value shows an empty cell, never a guess.

use novo_core::Value;

use crate::catalog::CatalogPart;
use crate::schema::Lifecycle;
use crate::sheet::property_label;

/// One line of the comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompareRow {
    pub name: String,
    /// One cell per part, in the order given; empty when the part says nothing.
    pub cells: Vec<String>,
    /// Whether two parts that state a value state different ones, or one states
    /// it and another does not.
    pub differs: bool,
}

/// The rows for `parts`: identity, price and size first, then the technical
/// data by key. Rows no part states are left out.
pub fn compare_parts(parts: &[&CatalogPart]) -> Vec<CompareRow> {
    let mut rows = Vec::new();
    let mut add = |name: &str, cells: Vec<String>| {
        if cells.iter().all(String::is_empty) {
            return;
        }
        let differs = cells.windows(2).any(|w| w[0] != w[1]);
        rows.push(CompareRow {
            name: name.to_owned(),
            cells,
            differs,
        });
    };
    let each = |f: &dyn Fn(&CatalogPart) -> String| parts.iter().map(|p| f(p)).collect::<Vec<_>>();
    add("Maker", each(&|p| p.manufacturer.clone()));
    add("Order number", each(&|p| p.order_number.clone()));
    add("Type", each(&|p| p.type_number.clone()));
    add("Description", each(&|p| p.description.clone()));
    add("Function", each(&|p| p.function.clone()));
    add(
        "Lifecycle",
        each(&|p| lifecycle_words(p.lifecycle).to_owned()),
    );
    add(
        "Replaced by",
        each(&|p| {
            p.replaced_by
                .as_ref()
                .map(|r| format!("{} {}", r.manufacturer, r.order_number))
                .unwrap_or_default()
        }),
    );
    add(
        "List price",
        each(&|p| {
            p.price
                .as_ref()
                .map(|price| {
                    let per = price.per_label();
                    let tail = if per.is_empty() {
                        String::new()
                    } else {
                        format!(" {per}")
                    };
                    format!("{:.2} {}{tail}", price.amount, price.currency)
                })
                .unwrap_or_default()
        }),
    );
    add(
        "Width x height x depth (mm)",
        each(&|p| {
            p.dimensions
                .map(|d| format!("{} x {} x {}", d.width_mm, d.height_mm, d.depth_mm))
                .unwrap_or_default()
        }),
    );
    add("Terminals", each(&|p| count(p.terminals.len())));
    add("Accessories", each(&|p| count(p.accessories.len())));
    let mut keys: Vec<&String> = parts.iter().flat_map(|p| p.data.keys()).collect();
    keys.sort();
    keys.dedup();
    for key in keys {
        let name = match property_label(key) {
            (label, Some(unit)) => format!("{label} ({unit})"),
            (label, None) => label,
        };
        add(
            &name,
            each(&|p| p.data.get(key).map(value_words).unwrap_or_default()),
        );
    }
    rows
}

fn count(n: usize) -> String {
    if n == 0 { String::new() } else { n.to_string() }
}

fn lifecycle_words(l: Lifecycle) -> &'static str {
    match l {
        Lifecycle::Active => "active",
        Lifecycle::PhasingOut => "phasing out",
        Lifecycle::Discontinued => "discontinued",
        Lifecycle::Unknown => "",
    }
}

fn value_words(v: &Value) -> String {
    match v {
        Value::Bool(b) => if *b { "yes" } else { "no" }.to_owned(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => f.to_string(),
        Value::Text(t) => t.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(order: &str, current: Option<i64>) -> CatalogPart {
        let mut p = CatalogPart::new("Maker", order);
        if let Some(a) = current {
            p.data.insert("rated_current_a".into(), Value::Int(a));
        }
        p
    }

    fn row<'a>(rows: &'a [CompareRow], name: &str) -> &'a CompareRow {
        rows.iter().find(|r| r.name == name).unwrap()
    }

    #[test]
    fn equal_values_do_not_differ_and_a_missing_one_does() {
        let (a, b, c) = (part("1", Some(16)), part("2", Some(16)), part("3", None));
        let rows = compare_parts(&[&a, &b]);
        assert!(!row(&rows, "Rated current (A)").differs);
        assert!(row(&rows, "Order number").differs);
        let rows = compare_parts(&[&a, &c]);
        let current = row(&rows, "Rated current (A)");
        assert_eq!(current.cells, ["16", ""]);
        assert!(current.differs);
    }

    #[test]
    fn rows_nothing_states_are_left_out() {
        let a = part("1", None);
        let rows = compare_parts(&[&a]);
        assert!(
            rows.iter()
                .all(|r| r.name != "Lifecycle" && r.name != "List price")
        );
    }
}
