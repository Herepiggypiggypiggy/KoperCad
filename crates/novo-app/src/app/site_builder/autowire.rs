//! The "Wire the gaps" page of the site report: what is still unconnected, with a button for each.

use eframe::egui;
use novo_site::report::autowire::{apply, suggestions};

use super::SiteBuilder;

/// Draws the page.
pub(super) fn show(ui: &mut egui::Ui, win: &mut SiteBuilder) {
    let p = crate::theme::ui_palette();
    let fixes = suggestions(&win.site, &win.ratings);
    if fixes.is_empty() {
        ui.label("Nothing left to wire: supplies, commands, bus and emergency stop are connected.");
        return;
    }
    ui.label(
        egui::RichText::new(
            "Each line adds one connection or puts one machine under the emergency stop. Check them against your design.",
        )
        .color(p.text_secondary),
    );
    let mut chosen = Vec::new();
    if ui.button(format!("Apply all {}", fixes.len())).clicked() {
        chosen = fixes.iter().map(|f| f.change.clone()).collect();
    }
    egui::Grid::new("site_autowire")
        .striped(true)
        .show(ui, |ui| {
            for f in &fixes {
                if ui.button("Apply").clicked() {
                    chosen.push(f.change.clone());
                }
                ui.label(&f.title);
                ui.end_row();
            }
        });
    if chosen.is_empty() {
        return;
    }
    for change in &chosen {
        if let Err(why) = apply(&mut win.site, change) {
            win.notice = Some(why);
            break;
        }
    }
    win.changed();
}
