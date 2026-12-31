//! Purchase lists: what the kitting plan says to buy, split into one list per supplier.
//!
//! Who sells what is the person's own list (`Maker = Supplier`, or an order number or item name
//! in place of the maker for an exception). A line nobody is named for goes to its maker; a stock
//! line without a maker goes to "No supplier yet". Prices come from the imported list prices and
//! are never guessed: a line without one has no total and is counted as unpriced.

use std::collections::BTreeMap;

use novo_core::Project;
use novo_util::csv::{field, guard, needs_guard};

use crate::kitting::KitPlan;
use crate::table::Cell;
use crate::{BillOfMaterials, Report, UnitPrice};

/// The list for lines no supplier can be named for.
pub const NO_SUPPLIER: &str = "No supplier yet";

/// The list price of one, by maker and order number.
pub type ListPrice<'a> = dyn Fn(&str, &str) -> Option<UnitPrice> + 'a;

/// One line to order.
#[derive(Debug, Clone, PartialEq)]
pub struct PurchaseLine {
    pub order_number: String,
    pub item: String,
    pub maker: String,
    pub quantity: f64,
    pub unit: &'static str,
    /// List price of one, with its currency.
    pub price_each: Option<(f64, String)>,
}

impl PurchaseLine {
    pub fn total(&self) -> Option<f64> {
        self.price_each.as_ref().map(|(p, _)| p * self.quantity)
    }
}

/// Everything to order from one supplier.
#[derive(Debug, Clone, PartialEq)]
pub struct PurchaseList {
    pub supplier: String,
    pub lines: Vec<PurchaseLine>,
    /// What the project needs that is on no list, in words: the same for every supplier.
    pub left_out: Vec<String>,
}

impl PurchaseList {
    /// Totals of the priced lines, one per currency.
    pub fn totals(&self) -> BTreeMap<String, f64> {
        let mut out = BTreeMap::new();
        for line in &self.lines {
            if let (Some((_, currency)), Some(total)) = (&line.price_each, line.total()) {
                *out.entry(currency.clone()).or_insert(0.0) += total;
            }
        }
        out
    }

    pub fn unpriced(&self) -> usize {
        self.lines.iter().filter(|l| l.price_each.is_none()).count()
    }

    /// The list as a CSV file. Text a spreadsheet would read as a formula is neutralised.
    pub fn to_csv(&self) -> String {
        let cell = |text: &str| {
            let text = if needs_guard(text) {
                guard(text, false)
            } else {
                text.to_owned()
            };
            field(&text, ',')
        };
        let mut out =
            String::from("Order number,Item,Maker,Quantity,Unit,Price each,Currency,Total\r\n");
        for l in &self.lines {
            let (price, currency) = match &l.price_each {
                Some((p, c)) => (crate::cost::price_text(*p), c.clone()),
                None => (String::new(), String::new()),
            };
            let total = l.total().map(|t| format!("{t:.2}")).unwrap_or_default();
            out.push_str(&format!(
                "{},{},{},{},{},{price},{},{total}\r\n",
                cell(&l.order_number),
                cell(&l.item),
                cell(&l.maker),
                novo_util::fmt::trim_decimals(l.quantity, 3),
                l.unit,
                cell(&currency),
            ));
        }
        for (currency, total) in self.totals() {
            out.push_str(&format!(
                ",Total at list price,,,,,{},{total:.2}\r\n",
                cell(&currency)
            ));
        }
        if self.unpriced() > 0 {
            out.push_str(&format!(
                ",Lines without a list price (not in the total),,{},,,,\r\n",
                self.unpriced()
            ));
        }
        for text in &self.left_out {
            out.push_str(&format!(",{},,,,,,\r\n", cell(text)));
        }
        out
    }
}

/// The cabinets, mounting plates, glands, lock nuts and gland plates of the bill of materials.
/// The shopping list of the workshop does not hold them: they are ordered by the piece.
fn cabinet_lines(project: &Project) -> Vec<(String, String, f64)> {
    let bom = BillOfMaterials.generate(project);
    let mut out = Vec::new();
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
            let item = format!("{} {}", cell("tag"), cell("description"));
            out.push((cell("order_number").to_string(), item, quantity));
        }
    }
    out
}

/// Devices and cables that have no part, and cables that have no length, in words.
fn left_out(project: &Project) -> Vec<String> {
    let mut out = Vec::new();
    let without_part = BillOfMaterials
        .generate(project)
        .section("without_parts")
        .map_or(0, |s| s.rows.len());
    if without_part > 0 {
        out.push(format!(
            "Not listed: {without_part} {} without a part",
            if without_part == 1 {
                "device or cable"
            } else {
                "devices or cables"
            }
        ));
    }
    let without_length = project
        .cables()
        .filter(|c| c.part.is_some() && c.length_m.is_none())
        .count();
    if without_length > 0 {
        out.push(format!(
            "Metres missing: {without_length} {} no length",
            if without_length == 1 {
                "cable has"
            } else {
                "cables have"
            }
        ));
    }
    out
}

fn same(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// The supplier named in `suppliers` for one of `keys`, the first key that is named winning.
fn supplier_of(suppliers: &str, keys: &[&str]) -> Option<String> {
    keys.iter().filter(|k| !k.is_empty()).find_map(|key| {
        suppliers.lines().find_map(|line| {
            let line = line.split('#').next().unwrap_or("");
            let (what, who) = line.split_once('=')?;
            (same(what, key) && !who.trim().is_empty()).then(|| who.trim().to_owned())
        })
    })
}

/// Splits the lines of `plan` that have something to buy into lists by supplier. `price` gives
/// the list price of one by maker and order number.
pub fn purchase_lists(
    plan: &KitPlan,
    project: &Project,
    price: &ListPrice<'_>,
) -> Vec<PurchaseList> {
    // Keyed without case: "Siemens" and "SIEMENS" are one list, under the first spelling.
    let mut lists: BTreeMap<String, (String, Vec<PurchaseLine>)> = BTreeMap::new();
    let shopping = plan.shopping.iter().filter(|l| l.buy > 0.0).map(|l| {
        (
            l.maker.clone(),
            l.order_number.clone(),
            l.item.clone(),
            l.buy,
            l.unit,
        )
    });
    let cabinet = cabinet_lines(project)
        .into_iter()
        .map(|(order, item, quantity)| (String::new(), order, item, quantity, "pcs"));
    for (maker, order_number, item, quantity, unit) in shopping.chain(cabinet) {
        let mut maker = maker.trim().to_owned();
        if maker.is_empty() && !order_number.is_empty() {
            // A line with an article number only: its maker, if only one part has that number.
            let mut makers = project
                .parts()
                .filter(|p| same(&p.order_number, &order_number))
                .map(|p| p.manufacturer.trim());
            if let Some(first) = makers.next()
                && makers.all(|m| same(m, first))
            {
                maker = first.to_owned();
            }
        }
        let supplier = supplier_of(&plan.settings.suppliers, &[&order_number, &item, &maker])
            .or_else(|| (!maker.is_empty()).then(|| maker.clone()))
            .unwrap_or_else(|| NO_SUPPLIER.to_owned());
        // A price per metre is no price for a piece or a reel, and the other way round.
        let price_each = price(&maker, &order_number)
            .filter(|p| p.per_metre == (unit == "m"))
            .map(|p| (p.each, p.currency));
        lists
            .entry(supplier.to_lowercase())
            .or_insert_with(|| (supplier, Vec::new()))
            .1
            .push(PurchaseLine {
                order_number,
                item,
                price_each,
                maker,
                quantity,
                unit,
            });
    }
    let left_out = left_out(project);
    lists
        .into_values()
        .map(|(supplier, lines)| PurchaseList {
            supplier,
            lines,
            left_out: left_out.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kitting::KitSettings;
    use crate::kitting::{Shop, ShopLine};
    use novo_core::{Command, Document, Part, PartId, Record};

    fn line(shop: Shop, item: &str, order: &str, buy: f64) -> ShopLine {
        ShopLine {
            shop,
            item: item.to_owned(),
            maker: if shop == Shop::Bom {
                "Siemens".to_owned()
            } else {
                String::new()
            },
            order_number: order.to_owned(),
            need: buy,
            unit: "pcs",
            have: 0.0,
            buy,
            note: String::new(),
        }
    }

    fn euro(each: f64, per_metre: bool) -> UnitPrice {
        UnitPrice {
            each,
            currency: "EUR".to_owned(),
            per_metre,
        }
    }

    #[test]
    fn a_price_per_metre_is_not_multiplied_by_pieces_and_one_maker_is_one_list() {
        let doc = Document::new(Project::new("p"));
        let mut second = line(Shop::Bom, "SIEMENS B", "B", 2.0);
        second.maker = "SIEMENS".to_owned();
        let plan = KitPlan {
            settings: KitSettings::default(),
            saw: Vec::new(),
            reels: Vec::new(),
            picks: Vec::new(),
            shopping: vec![line(Shop::Bom, "Siemens A", "A", 2.0), second],
            problems: Vec::new(),
        };
        let price = |_: &str, _: &str| Some(euro(2.0, true));
        let lists = purchase_lists(&plan, doc.project(), &price);
        assert_eq!(lists.len(), 1);
        assert_eq!(lists[0].unpriced(), 2);
        assert!(lists[0].totals().is_empty());
    }

    #[test]
    fn lines_go_to_the_named_supplier_else_the_maker_and_only_what_is_to_buy() {
        let mut doc = Document::new(Project::new("p"));
        doc.execute(Command::Insert {
            record: Record::Part(Part {
                id: PartId::from(900_u64),
                manufacturer: "Siemens".to_owned(),
                order_number: "3RT2015".to_owned(),
                type_number: String::new(),
                description: String::new(),
                properties: Default::default(),
            }),
        })
        .unwrap();
        let settings = KitSettings {
            suppliers: "siemens = Rexel\nDIN rail 2000 mm bar = Rail shop".to_owned(),
            ..Default::default()
        };
        let plan = KitPlan {
            settings,
            saw: Vec::new(),
            reels: Vec::new(),
            picks: Vec::new(),
            shopping: vec![
                line(Shop::Bom, "Siemens 3RT2015", "3RT2015", 2.0),
                line(Shop::Stock, "DIN rail 2000 mm bar", "", 1.0),
                line(Shop::Stock, "M4 screws", "", 100.0),
                line(Shop::Bom, "In stock", "X", 0.0),
            ],
            problems: Vec::new(),
        };
        let price = |_: &str, order: &str| (order == "3RT2015").then(|| euro(10.5, false));
        let lists = purchase_lists(&plan, doc.project(), &price);
        let names: Vec<_> = lists.iter().map(|l| l.supplier.as_str()).collect();
        assert_eq!(names, [NO_SUPPLIER, "Rail shop", "Rexel"]);
        let rexel = &lists[2];
        assert_eq!(rexel.totals()["EUR"], 21.0);
        assert_eq!(rexel.unpriced(), 0);
        assert!(
            rexel
                .to_csv()
                .contains("3RT2015,Siemens 3RT2015,Siemens,2,pcs,10.50,EUR,21.00")
        );
        assert_eq!(lists[0].unpriced(), 1);
        let csv = rexel.to_csv();
        assert!(csv.contains(",Total at list price,,,,,EUR,21.00"), "{csv}");
        assert!(
            lists[0]
                .to_csv()
                .contains(",Lines without a list price (not in the total),,1,"),
        );
    }

    #[test]
    fn the_cabinet_is_on_a_list_and_its_remark_is_not() {
        let mut doc = Document::new(Project::new("p"));
        doc.transact("cabinet", |tx| {
            let id = tx.add_structure(novo_core::DeviceTag::parse("+CAB")?, "Cabinet", true)?;
            tx.update::<novo_core::Structure>(id, |s| {
                let spec = novo_layout::spec::EnclosureSpec {
                    article: "AE 1".to_owned(),
                    ..Default::default()
                };
                spec.write(&mut s.properties);
            })
        })
        .unwrap();
        let plan = KitPlan {
            settings: KitSettings::default(),
            saw: Vec::new(),
            reels: Vec::new(),
            picks: Vec::new(),
            shopping: Vec::new(),
            problems: Vec::new(),
        };
        let lists = purchase_lists(&plan, doc.project(), &|_, _| None);
        assert_eq!(lists.len(), 1);
        assert_eq!(lists[0].lines.len(), 1, "{:?}", lists[0].lines);
        assert_eq!(lists[0].lines[0].order_number, "AE 1");
        let estimate = crate::CostEstimate::of(doc.project(), &|_, _| None);
        assert_eq!(estimate.lines.len(), 1, "{:?}", estimate.lines);
    }
}
