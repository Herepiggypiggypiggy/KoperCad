//! Material cost estimate: the bill of materials at the list prices of the parts catalog.
//!
//! Where the user finds it: Reports > Export centre > Export cost estimate, or Ctrl+K
//! "cost".

use std::path::PathBuf;

use novo_parts::{Catalog, PartKey};
use novo_reports::{CostEstimate, UnitPrice};

use super::{Level, NovoApp};

impl NovoApp {
    /// Writes the estimate as CSV next to the project.
    pub(super) fn export_cost(&mut self) -> Option<PathBuf> {
        let project = self.machine()?;
        let catalog = match self.wb.parts_ui.catalog.get() {
            Some(c) if !c.is_empty() => c.clone(),
            _ => Catalog::load_default().unwrap_or_else(|_| Catalog::starter()),
        };
        let price = |maker: &str, order: &str| {
            let price = catalog.get(&PartKey::new(maker, order))?.price.as_ref()?;
            Some(UnitPrice {
                each: price.each(),
                currency: price.currency.clone(),
                per_metre: price.unit == "m",
            })
        };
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
                what.push_str(&format!(", {} lines without a price", estimate.unpriced()));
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
