//! The cause-and-effect page of the site report.

use eframe::egui;
use novo_site::report::causes::{self, matrix};

use super::SiteBuilder;

/// Draws the matrix. Returns a file to save when asked.
pub(super) fn show(ui: &mut egui::Ui, win: &SiteBuilder) -> Option<(String, String)> {
    let p = crate::theme::ui_palette();
    let m = matrix(&win.site);
    if m.causes.is_empty() {
        ui.label("No safety function or interlock on this site. Place an E-stop chain and link it, or start from a template.");
        for f in &m.findings {
            ui.colored_label(p.warning, f);
        }
        return None;
    }
    ui.label(
        egui::RichText::new(
            "What the site model says each cause does to each machine. A review aid, not a validation of a safety function.",
        )
        .color(p.text_secondary),
    );
    for f in &m.findings {
        ui.colored_label(p.warning, f);
    }
    let save = ui
        .button("Save matrix as CSV…")
        .clicked()
        .then(|| ("cause-and-effect.csv".to_string(), causes::to_csv(&m)));
    egui::Grid::new("site_causes").striped(true).show(ui, |ui| {
        for h in ["Cause", "Kind", "Detected by", "Reset"] {
            ui.label(egui::RichText::new(h).strong());
        }
        for (_, tag, name) in &m.effects {
            ui.label(egui::RichText::new(tag).strong())
                .on_hover_text(name);
        }
        ui.end_row();
        for (r, c) in m.causes.iter().enumerate() {
            ui.label(&c.name);
            ui.label(&c.kind);
            ui.label(c.detected_by.join(", "));
            ui.label(&c.reset);
            for e in 0..m.effects.len() {
                ui.label(m.cell(r, e));
            }
            ui.end_row();
        }
    });
    save
}
