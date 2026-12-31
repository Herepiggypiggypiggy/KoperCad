//! Material cost estimate: the bill of materials priced with the list prices of the catalog.
//!
//! It is an estimate of material at list price, not an offer: no discounts, no labour, no tax.
//! A line without a list price is listed without a total and counted, never guessed. Totals are
//! kept per currency; nothing is converted.

use std::collections::BTreeMap;

use novo_core::Project;
use novo_util::csv::{field, guard, needs_guard};

use crate::table::Cell;
use crate::{BillOfMaterials, Report};

/// A catalog list price for one unit.
#[derive(Debug, Clone, PartialEq)]
pub struct UnitPrice {
    pub each: f64,
    pub currency: String,
    /// The price is per metre (cable), not per piece.
    pub per_metre: bool,
}

/// A unit price with two decimals, or up to four when it needs them (a ferrule at 0.0035).
pub(crate) fn price_text(each: f64) -> String {
    let mut text = format!("{each:.4}");
    for _ in 0..2 {
        if text.ends_with('0') {
            text.pop();
        }
    }
    text
}

/// One article of the estimate.
#[derive(Debug, Clone, PartialEq)]
pub struct CostLine {
    pub maker: String,
    pub order_number: String,
    pub description: String,
    pub quantity: f64,
    pub unit: &'static str,
    pub price: Option<UnitPrice>,
}

impl CostLine {
    pub fn total(&self) -> Option<f64> {
        self.price.as_ref().map(|p| p.each * self.quantity)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CostEstimate {
    pub lines: Vec<CostLine>,
    /// Devices and cables that have no part at all.
    pub without_part: usize,
    /// Cables of a part priced per metre that have no length, so are in no total.
    pub without_length: usize,
}

impl CostEstimate {
    /// Prices the bill of materials of `project`; `price` looks one article up by maker and
    /// order number.
    pub fn of(project: &Project, price: &dyn Fn(&str, &str) -> Option<UnitPrice>) -> Self {
        let bom = BillOfMaterials.generate(project);
        let mut lines = Vec::new();
        if let Some(parts) = bom.section("parts") {
            for row in &parts.rows {
                let cell = |key: &str| {
                    parts
                        .column(key)
                        .and_then(|i| row.cells.get(i))
                        .cloned()
                        .unwrap_or(Cell::Empty)
                };
                let number = |key: &str| match cell(key) {
                    Cell::Int(n) => Some(n as f64),
                    Cell::Number(n) => Some(n),
                    _ => None,
                };
                let maker = cell("manufacturer").to_string();
                let order_number = cell("order_number").to_string();
                let found = price(&maker, &order_number);
                let metres = number("length_m");
                // A cable priced per metre needs a length; without one there is no total.
                let (quantity, unit, found) = match (&found, metres) {
                    (Some(p), Some(m)) if p.per_metre => (m, "m", found),
                    (Some(p), None) if p.per_metre => (0.0, "m", None),
                    _ => (number("quantity").unwrap_or(1.0), "pcs", found),
                };
                lines.push(CostLine {
                    description: cell("description").to_string(),
                    maker,
                    order_number,
                    quantity,
                    unit,
                    price: found,
                });
            }
        }
        // The cabinet itself and what goes through its walls are lines of the bill too.
        for id in ["enclosure", "entries"] {
            let Some(section) = bom.section(id) else {
                continue;
            };
            for row in &section.rows {
                let cell = |key: &str| {
                    section
                        .column(key)
                        .and_then(|i| row.cells.get(i))
                        .cloned()
                        .unwrap_or(Cell::Empty)
                };
                // No quantity is a remark about the cabinet, not a thing to buy.
                let quantity = match cell("quantity") {
                    Cell::Int(n) => n as f64,
                    Cell::Number(n) => n,
                    _ => continue,
                };
                let order_number = cell("order_number").to_string();
                lines.push(CostLine {
                    price: price("", &order_number).filter(|p| !p.per_metre),
                    maker: String::new(),
                    order_number,
                    description: format!("{} {}", cell("tag"), cell("description")),
                    quantity,
                    unit: "pcs",
                });
            }
        }
        let without_length = project
            .cables()
            .filter(|c| c.length_m.is_none())
            .filter_map(|c| project.part(c.part?))
            .filter(|p| {
                price(&p.manufacturer, &p.order_number).is_some_and(|price| price.per_metre)
            })
            .count();
        CostEstimate {
            without_length,
            lines,
            without_part: bom.section("without_parts").map_or(0, |s| s.rows.len()),
        }
    }

    pub fn totals(&self) -> BTreeMap<String, f64> {
        let mut out = BTreeMap::new();
        for line in &self.lines {
            if let (Some(p), Some(total)) = (&line.price, line.total()) {
                *out.entry(p.currency.clone()).or_insert(0.0) += total;
            }
        }
        out
    }

    pub fn unpriced(&self) -> usize {
        self.lines.iter().filter(|l| l.price.is_none()).count()
    }

    /// The lines as CSV, then one total row per currency and what the totals leave out.
    pub fn to_csv(&self) -> String {
        let cell = |text: &str| {
            let text = if needs_guard(text) {
                guard(text, false)
            } else {
                text.to_owned()
            };
            field(&text, ',')
        };
        let mut out = String::from(
            "Maker,Order number,Description,Quantity,Unit,Price each,Currency,Total\r\n",
        );
        for l in &self.lines {
            let (each, currency) = match &l.price {
                Some(p) => (price_text(p.each), p.currency.clone()),
                None => (String::new(), String::new()),
            };
            let total = l.total().map(|t| format!("{t:.2}")).unwrap_or_default();
            out.push_str(&format!(
                "{},{},{},{},{},{each},{},{total}\r\n",
                cell(&l.maker),
                cell(&l.order_number),
                cell(&l.description),
                novo_util::fmt::trim_decimals(l.quantity, 3),
                l.unit,
                cell(&currency),
            ));
        }
        for (currency, total) in self.totals() {
            out.push_str(&format!(
                ",,Total at list price,,,,{},{total:.2}\r\n",
                cell(&currency)
            ));
        }
        if self.unpriced() > 0 {
            out.push_str(&format!(
                ",,Lines without a list price (not in the total),{},,,,\r\n",
                self.unpriced()
            ));
        }
        if self.without_part > 0 {
            out.push_str(&format!(
                ",,Devices and cables without a part (not in the total),{},,,,\r\n",
                self.without_part
            ));
        }
        if self.without_length > 0 {
            out.push_str(&format!(
                ",,Cables without a length (not in the total),{},,,,\r\n",
                self.without_length
            ));
        }
        out.push_str(",,Not included: mounting rail; cable duct and wire,,,,,\r\n");
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::{Command, Document, Part, PartId, Record};

    fn project() -> Document {
        let mut doc = Document::new(Project::new("p"));
        for (id, order) in [(900_u64, "A1"), (901, "B2")] {
            doc.execute(Command::Insert {
                record: Record::Part(Part {
                    id: PartId::from(id),
                    manufacturer: "Acme".to_owned(),
                    order_number: order.to_owned(),
                    type_number: String::new(),
                    description: String::new(),
                    properties: Default::default(),
                }),
            })
            .unwrap();
        }
        doc.transact("devices", |tx| {
            for (tag, part) in [("-K1", 900_u64), ("-K2", 900), ("-Q1", 901)] {
                let id = tx.add_device(tag.parse().unwrap(), "")?;
                tx.update::<novo_core::Device>(id, |d| d.parts = vec![PartId::from(part)])?;
            }
            tx.add_device("-S1".parse().unwrap(), "")?;
            Ok(())
        })
        .unwrap();
        doc
    }

    #[test]
    fn a_cable_without_a_length_is_counted_and_a_small_price_keeps_its_digits() {
        assert_eq!(price_text(0.0035), "0.0035");
        assert_eq!(price_text(12.5), "12.50");
        let mut doc = project();
        doc.transact("cables", |tx| {
            for (tag, length) in [("-W1", Some(10.0)), ("-W2", None)] {
                let id = tx.add_cable(tag.parse().unwrap(), Vec::new())?;
                tx.update::<novo_core::Cable>(id, |c| {
                    c.part = Some(PartId::from(900_u64));
                    c.length_m = length;
                })?;
            }
            Ok(())
        })
        .unwrap();
        let price = |_: &str, _: &str| {
            Some(UnitPrice {
                each: 2.0,
                currency: "EUR".to_owned(),
                per_metre: true,
            })
        };
        let estimate = CostEstimate::of(doc.project(), &price);
        assert_eq!(estimate.without_length, 1);
        let csv = estimate.to_csv();
        assert!(
            csv.contains("Cables without a length (not in the total),1"),
            "{csv}"
        );
        assert!(csv.contains("Not included: mounting rail"), "{csv}");
    }

    #[test]
    fn totals_add_priced_lines_and_say_what_is_left_out() {
        let doc = project();
        let price = |_: &str, order: &str| {
            (order == "A1").then(|| UnitPrice {
                each: 12.5,
                currency: "EUR".to_owned(),
                per_metre: false,
            })
        };
        let estimate = CostEstimate::of(doc.project(), &price);
        assert_eq!(estimate.totals()["EUR"], 25.0);
        assert_eq!(estimate.unpriced(), 1);
        assert_eq!(estimate.without_part, 1);
        let csv = estimate.to_csv();
        assert!(csv.contains("Acme,A1,,2,pcs,12.50,EUR,25.00"), "{csv}");
        assert!(csv.contains("Total at list price,,,,EUR,25.00"), "{csv}");
    }
}
