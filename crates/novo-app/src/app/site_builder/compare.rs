//! The "Variants" page of the site report: keep the figures of the site, change it, and see what
//! the change does.

use eframe::egui;
use novo_site::model::SiteVariant;
use novo_site::report::cables::Schedule;
use novo_site::report::compare::{self, FIGURES, figures, judge};
use novo_site::report::load::LoadBalance;

use super::SiteBuilder;

fn show_value(v: f64, unit: &str, currency: &str) -> String {
    let unit = if unit == "money" { currency } else { unit };
    let text = if v.abs() >= 100.0 || v.fract() == 0.0 {
        format!("{v:.0}")
    } else {
        format!("{v:.1}")
    };
    format!("{text} {unit}").trim_end().to_string()
}

/// Draws the page. Returns a file to save when asked.
pub(super) fn show(
    ui: &mut egui::Ui,
    win: &mut SiteBuilder,
    balance: &LoadBalance,
    cables: &Schedule,
) -> Option<(String, String)> {
    let p = crate::theme::ui_palette();
    let run = super::energy::day_run(win);
    let now = figures(&win.site, &win.ratings, balance, cables, &run);
    ui.label(
        egui::RichText::new(
            "Keep the figures, change the site, and compare. All figures are planning values.",
        )
        .color(p.text_secondary),
    );
    let mut save = None;
    let mut remove = None;
    ui.horizontal(|ui| {
        let name = format!(
            "Variant {}",
            (b'A' + (win.site.variants.len() % 26) as u8) as char
        );
        if ui.button(format!("Keep as {name}")).clicked() {
            win.site.variants.push(SiteVariant {
                name,
                figures: now.clone(),
            });
            win.changed();
        }
        if !win.site.variants.is_empty() && ui.button("Save comparison as CSV…").clicked() {
            save = Some((
                "variants.csv".to_string(),
                compare::to_csv(&now, &win.site.variants),
            ));
        }
    });
    let currency = win.site.economics.currency.clone();
    egui::Grid::new("site_variants")
        .striped(true)
        .show(ui, |ui| {
            ui.label(egui::RichText::new("Figure").strong());
            ui.label(egui::RichText::new("Now").strong());
            for (n, v) in win.site.variants.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&v.name).strong());
                    if ui.small_button("Remove").clicked() {
                        remove = Some(n);
                    }
                });
            }
            ui.end_row();
            for (key, unit, better) in FIGURES {
                let current = now.get(key).copied().unwrap_or(0.0);
                ui.label(key);
                ui.label(show_value(current, unit, &currency));
                for v in &win.site.variants {
                    let Some(&then) = v.figures.get(key) else {
                        ui.label("");
                        continue;
                    };
                    let text = show_value(then, unit, &currency);
                    // Coloured by what the present site does against the kept one.
                    match judge(better, current, then) {
                        Some(true) => ui.colored_label(p.success, format!("{text} (now better)")),
                        Some(false) => ui.colored_label(p.warning, format!("{text} (now worse)")),
                        None => ui.label(text),
                    };
                }
                ui.end_row();
            }
        });
    if let Some(n) = remove {
        win.site.variants.remove(n);
        win.changed();
    }
    save
}
