//! Material cost estimate: the bill of materials at the list prices of the parts catalog.
//!
//! Where the user finds it: Reports > Export centre > Export cost estimate, or Ctrl+K
//! "cost".

use std::path::PathBuf;

use novo_parts::{Catalog, CatalogPart, PartKey};
use novo_reports::{CostEstimate, UnitPrice};

use super::{Level, NovoApp};

/// The list price of one piece or one metre. A price per pair, kilogram or other unit cannot
/// be multiplied by the bill's quantities, so it counts as no price.
pub(super) fn unit_price(part: &CatalogPart) -> Option<UnitPrice> {
    let price = part.price.as_ref()?;
    matches!(price.unit.as_str(), "" | "m").then(|| UnitPrice {
        each: price.each(),
        currency: price.currency.clone(),
        per_metre: price.unit == "m",
    })
}

/// The list price of an article. The bill of materials names no maker for cabinets and glands:
/// then the article number is enough, when only one maker in the catalog has it.
pub(super) fn list_price(catalog: &Catalog, maker: &str, order: &str) -> Option<UnitPrice> {
    if !maker.is_empty() || order.is_empty() {
        return unit_price(catalog.get(&PartKey::new(maker, order))?);
    }
    let mut hits = catalog
        .parts()
        .iter()
        .filter(|p| p.order_number.eq_ignore_ascii_case(order.trim()));
    let first = hits.next()?;
    if hits.next().is_some() {
        return None;
    }
    unit_price(first)
}

impl NovoApp {
    /// Writes the estimate as CSV next to the project.
    pub(super) fn export_cost(&mut self) -> Option<PathBuf> {
        let project = self.machine()?;
        let catalog = match self.wb.parts_ui.catalog.get() {
            Some(c) if !c.is_empty() => c.clone(),
            _ => Catalog::load_default().unwrap_or_else(|_| Catalog::starter()),
        };
        let price = |maker: &str, order: &str| list_price(&catalog, maker, order);
        let estimate = CostEstimate::of(&project, &price);
        if estimate.lines.is_empty() {
            self.message(
                Level::Info,
                "Nothing to price yet: assign parts to the devices first",
            );
            return None;
        }
        let path = self.bench_path("cost estimate", "csv")?;
        let totals: Vec<String> = estimate
            .totals()
            .into_iter()
            .map(|(currency, total)| format!("{total:.2} {currency}"))
            .collect();
        let what = if totals.is_empty() {
            "cost estimate (no list prices yet)".to_owned()
        } else {
            let mut what = format!("cost estimate ({} at list price", totals.join(" and "));
            if estimate.unpriced() > 0 {
                let n = estimate.unpriced();
                let lines = if n == 1 { "line" } else { "lines" };
                what.push_str(&format!(", {n} {lines} without a price"));
            }
            what.push(')');
            what
        };
        self.bench_write("export.cost", &path, estimate.to_csv().as_bytes(), &what)
    }
}

#[cfg(test)]
mod tests {
    use crate::app::gate1_tests::Drive;

    #[test]
    fn a_price_per_kilogram_is_no_price_per_piece() {
        let mut part: novo_parts::CatalogPart = serde_json::from_value(serde_json::json!({
            "manufacturer": "Acme", "order_number": "K", "function": "other",
            "price": {"amount": 5.0, "currency": "EUR", "unit": "kg"},
        }))
        .unwrap();
        assert!(super::unit_price(&part).is_none());
        part.price.as_mut().unwrap().unit = "m".to_owned();
        assert!(super::unit_price(&part).unwrap().per_metre);
    }

    #[test]
    fn a_cabinet_is_priced_by_its_article_number_alone() {
        let part: novo_parts::CatalogPart = serde_json::from_value(serde_json::json!({
            "manufacturer": "Acme", "order_number": "AE1", "function": "other",
            "price": {"amount": 250.0, "currency": "EUR", "unit": ""},
        }))
        .unwrap();
        let mut catalog = novo_parts::Catalog::starter();
        catalog.upsert(part);
        let price = super::list_price(&catalog, "", "ae1").expect("priced");
        assert_eq!(price.each, 250.0);
    }

    #[test]
    fn the_command_writes_the_estimate_of_an_example() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run_command(&ctx, "file.example_starter", None);
        d.frame();
        d.app.set_output_folder(Some(dir.path().to_owned()));
        assert!(crate::app::workbench::app_runs("export.cost"));
        let path = d.app.export_cost().expect("an estimate is written");
        let text = std::fs::read_to_string(path).unwrap();
        assert!(text.starts_with("Maker,Order number"), "{text}");
    }
}
