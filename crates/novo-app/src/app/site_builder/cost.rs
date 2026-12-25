//! The cost tab of the site report: the estimate from `novo_site::report::cost`, and the rates it
//! counts with, which can be changed and are saved with the site.

use eframe::egui;
use novo_site::report::cables::Schedule;
use novo_site::report::cost::{self, RATES};
use novo_theme::kit;

use super::SiteBuilder;

/// Draws the tab; returns a file name and CSV text when the user asks to save.
pub(super) fn show(
    ui: &mut egui::Ui,
    win: &mut SiteBuilder,
    schedule: &Schedule,
) -> Option<(String, String)> {
    let p = crate::theme::ui_palette();
    let mut save = None;
    let e = cost::estimate(&win.site, schedule);
    let currency = win.site.economics.currency.clone();
    ui.label(egui::RichText::new(format!("Budget estimate: {:.0} {currency}", e.total)).strong());
    if ui.button("Save estimate as CSV…").clicked() {
        save = Some(("cost-estimate.csv".into(), cost::to_csv(&win.site, &e)));
    }
    egui::Grid::new("site_cost_groups").show(ui, |ui| {
        for (g, amount) in &e.by_group {
            ui.label(g.label());
            ui.label(format!("{amount:.0} {currency}"));
            ui.end_row();
        }
    });
    let mut changed = Vec::new();
    let mut reset = false;
    egui::CollapsingHeader::new("Rates")
        .id_salt("site_cost_rates")
        .show(ui, |ui| {
            egui::Grid::new("site_cost_rate_grid")
                .striped(true)
                .show(ui, |ui| {
                    for r in &RATES {
                        ui.label(r.label);
                        let mut v = cost::value(&win.site.economics, r.key);
                        if ui
                            .add(
                                kit::NumberField::new(&mut v)
                                    .range(0.0..=1_000_000.0)
                                    .step((r.default / 100.0).max(0.01)),
                            )
                            .changed()
                        {
                            changed.push((r.key, v));
                        }
                        ui.label(r.unit.replace("money", &currency));
                        ui.end_row();
                    }
                });
            reset = ui
                .add_enabled(
                    !win.site.economics.rates.is_empty(),
                    egui::Button::new("Back to the planning figures"),
                )
                .clicked();
        });
    egui::Grid::new("site_cost_lines")
        .striped(true)
        .show(ui, |ui| {
            for h in ["Line", "Quantity", "Price", "Amount", "Based on"] {
                ui.label(egui::RichText::new(h).strong());
            }
            ui.end_row();
            for l in &e.lines {
                ui.label(&l.description);
                ui.label(format!("{:.0} {}", l.quantity, l.unit));
                ui.label(format!("{:.2}", l.unit_price));
                ui.label(format!("{:.0}", l.amount()));
                ui.label(egui::RichText::new(&l.assumption).color(p.text_secondary));
                ui.end_row();
            }
        });
    ui.label(
        egui::RichText::new(
            "Planning prices for comparing choices. Replace them with your own quotes; this is not a tender.",
        )
        .color(p.text_secondary),
    );
    if reset || !changed.is_empty() {
        if reset {
            win.site.economics.rates.clear();
        }
        for (key, v) in changed {
            win.site.economics.rates.insert(key.to_string(), v);
        }
        win.changed();
    }
    save
}
