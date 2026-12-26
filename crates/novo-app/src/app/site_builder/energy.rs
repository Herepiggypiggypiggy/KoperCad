//! The energy tab of the site report. The figures come from `novo_site::report::energy`; here
//! the working time, the price and the running share of each machine can be changed.

use eframe::egui;
use novo_site::model::InstanceId;
use novo_site::report::energy::{self, Energy, IDLE_SHARE, RUN_PERCENT};
use novo_site::report::throughput::{Throughput, Unit, throughput};
use novo_theme::kit;

use super::SiteBuilder;

/// The throughput of one working day, run again only when the site changed.
pub(super) fn day_run(win: &mut SiteBuilder) -> Throughput {
    if let Some((site, t)) = &win.day_run
        && *site == win.site
    {
        return t.clone();
    }
    let t = throughput(
        &win.site,
        &win.ratings,
        win.site.economics.hours_per_day * 60.0,
    );
    win.day_run = Some((win.site.clone(), t.clone()));
    t
}

/// Draws the tab; returns a file name and CSV text when the user asks to save.
pub(super) fn show(ui: &mut egui::Ui, win: &mut SiteBuilder) -> Option<(String, String)> {
    let p = crate::theme::ui_palette();
    let mut save = None;
    let mut eco = win.site.economics.clone();
    ui.horizontal(|ui| {
        ui.label("Working day");
        ui.add(
            kit::NumberField::new(&mut eco.hours_per_day)
                .range(1.0..=24.0)
                .step(0.25)
                .unit("h")
                .width(72.0),
        );
        ui.label("Days a year");
        ui.add(
            kit::NumberField::new(&mut eco.days_per_year)
                .range(1.0..=366.0)
                .step(1.0)
                .decimals(0)
                .width(56.0),
        );
        ui.label(format!("Price per kWh ({})", eco.currency));
        ui.add(
            kit::NumberField::new(&mut eco.price_per_kwh)
                .range(0.0..=10.0)
                .step(0.005)
                .decimals(3)
                .width(72.0),
        );
    });
    let changed_eco = eco != win.site.economics;
    if changed_eco {
        win.site.economics = eco;
    }
    let run = day_run(win);
    let e: Energy = energy::energy(&win.site, &win.ratings, &run);
    if ui.button("Save energy as CSV…").clicked() {
        save = Some(("energy.csv".into(), energy::to_csv(&win.site, &e)));
    }
    ui.label(
        egui::RichText::new(format!(
            "{:.0} kWh a working day, {:.0} kWh a year, {:.0} {} a year",
            e.kwh_per_day, e.kwh_per_year, e.cost_per_year, win.site.economics.currency
        ))
        .strong(),
    );
    for (unit, kwh) in &e.per_unit {
        ui.label(match unit {
            Unit::Items => format!("{kwh:.2} kWh per 1000 items delivered"),
            Unit::Litres => format!("{kwh:.2} kWh per m³ delivered"),
        });
    }
    let mut changed: Vec<(InstanceId, f64)> = Vec::new();
    egui::Grid::new("site_energy").striped(true).show(ui, |ui| {
        for h in [
            "Machine",
            "Input",
            "Running",
            "Waiting",
            "Hours",
            "kWh a day",
        ] {
            ui.label(egui::RichText::new(h).strong());
        }
        ui.end_row();
        for r in &e.rows {
            ui.label(format!("{} {}", r.tag, r.name));
            ui.label(format!("{:.2} kW", r.input_kw));
            if r.from_throughput {
                ui.label(format!("{:.0} %", r.full_share * 100.0))
                    .on_hover_text("From the throughput run of one working day");
            } else {
                let mut v = r.full_share * 100.0;
                if ui
                    .add(
                        kit::NumberField::new(&mut v)
                            .range(0.0..=100.0)
                            .step(1.0)
                            .decimals(0)
                            .unit("%")
                            .width(64.0),
                    )
                    .changed()
                {
                    changed.push((r.instance, v));
                }
            }
            ui.label(format!("{:.0} %", r.idle_share * 100.0));
            ui.label(format!("{:.0} h", r.hours_per_day));
            ui.label(format!("{:.1}", r.kwh_per_day));
            ui.end_row();
        }
    });
    ui.label(
        egui::RichText::new(format!(
            "Planning estimate: rated current with a typical power factor; a waiting machine draws {:.0} %. Control supplies stay on all year. Not a meter reading.",
            IDLE_SHARE * 100.0
        ))
        .color(p.text_secondary),
    );
    if changed_eco || !changed.is_empty() {
        for (id, v) in changed {
            if let Ok(i) = win.site.instance_mut(id) {
                i.wizard.insert(RUN_PERCENT.to_string(), format!("{v:.0}"));
            }
        }
        win.changed();
    }
    save
}
