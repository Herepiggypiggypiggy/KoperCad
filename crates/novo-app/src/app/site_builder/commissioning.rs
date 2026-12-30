//! The test sheets page of the site report: the commissioning plan of the site, ticked off here
//! and saved with the site.

use eframe::egui;
use novo_site::report::cables::Schedule;
use novo_site::report::causes::matrix;
use novo_site::report::commissioning::{self, PHASES, plan};
use novo_site::report::io::io_report;

use super::SiteBuilder;

/// Draws the plan. Returns a file to save when asked.
pub(super) fn show(
    ui: &mut egui::Ui,
    win: &mut SiteBuilder,
    cables: &Schedule,
) -> Option<(String, String)> {
    let p = crate::theme::ui_palette();
    let io = io_report(&win.site, &win.ratings, cables);
    let list = plan(&win.site, &win.ratings, &io, &matrix(&win.site));
    if list.is_empty() {
        ui.label("Place machines first; the plan is made from them.");
        return None;
    }
    let done = list
        .iter()
        .filter(|c| win.site.commissioned.contains(&c.key))
        .count();
    ui.label(egui::RichText::new(format!("{done} of {} checks done", list.len())).strong());
    ui.add(egui::ProgressBar::new(done as f32 / list.len() as f32).desired_width(320.0));
    ui.label(
        egui::RichText::new(
            "A starting plan made from the site. It does not replace the tests of the installation standard.",
        )
        .color(p.text_secondary),
    );
    let mut save = None;
    ui.horizontal(|ui| {
        if ui.button("Save test sheets for printing…").clicked() {
            save = Some((
                "test-sheets.html".to_string(),
                commissioning::to_html(&win.site, &list),
            ));
        }
        if ui.button("Save as CSV…").clicked() {
            save = Some((
                "test-sheets.csv".to_string(),
                commissioning::to_csv(&win.site, &list),
            ));
        }
    });
    let mut ticks = Vec::new();
    for phase in PHASES {
        let rows: Vec<_> = list.iter().filter(|c| c.phase == phase).collect();
        if rows.is_empty() {
            continue;
        }
        let ticked = rows
            .iter()
            .filter(|c| win.site.commissioned.contains(&c.key))
            .count();
        ui.add_space(6.0);
        egui::CollapsingHeader::new(format!("{} ({ticked}/{})", phase.label(), rows.len()))
            .id_salt(phase.label())
            .default_open(ticked < rows.len())
            .show(ui, |ui| {
                egui::Grid::new(("sheet", phase.label()))
                    .striped(true)
                    .show(ui, |ui| {
                        for c in rows {
                            let mut on = win.site.commissioned.contains(&c.key);
                            if ui.checkbox(&mut on, &c.tag).changed() {
                                ticks.push((c.key.clone(), on));
                            }
                            ui.label(&c.what);
                            ui.label(egui::RichText::new(&c.expected).color(p.text_secondary));
                            ui.end_row();
                        }
                    });
            });
    }
    if !ticks.is_empty() {
        for (key, on) in ticks {
            if on {
                win.site.commissioned.insert(key);
            } else {
                win.site.commissioned.remove(&key);
            }
        }
        win.changed();
    }
    save
}
