//! The throughput tab of the site report: a shift run over the process path, the bottleneck,
//! and the settings of each station. The simulation is `novo_site::report::throughput`.

use eframe::egui;
use novo_site::report::throughput::{
    AVAILABILITY, BUFFER, RATE_SCALE, REPAIR, Settings, Shares, Throughput, throughput,
};
use novo_theme::kit;

use super::SiteBuilder;

/// The run for the site as it is now; a new one only when the site or the shift changed.
fn run(win: &mut SiteBuilder) -> Throughput {
    if let Some((site, h, t)) = &win.throughput
        && *site == win.site
        && *h == win.shift_h
    {
        return t.clone();
    }
    let t = throughput(&win.site, &win.ratings, win.shift_h * 60.0);
    win.throughput = Some((win.site.clone(), win.shift_h, t.clone()));
    t
}

fn bar(ui: &mut egui::Ui, s: Shares) {
    let p = crate::theme::ui_palette();
    let (resp, painter) = ui.allocate_painter(egui::Vec2::new(160.0, 12.0), egui::Sense::hover());
    let r = resp.rect;
    let mut x = r.min.x;
    for (share, colour) in [
        (s.working, p.success),
        (s.starved, p.warning),
        (s.blocked, p.info),
        (s.down, p.error),
    ] {
        let w = r.width() * share as f32;
        painter.rect_filled(
            egui::Rect::from_min_size(egui::pos2(x, r.min.y), egui::vec2(w, r.height())),
            0.0,
            colour,
        );
        x += w;
    }
    resp.on_hover_text(format!(
        "working {:.0} %, starved {:.0} %, blocked {:.0} %, broken {:.0} %",
        s.working * 100.0,
        s.starved * 100.0,
        s.blocked * 100.0,
        s.down * 100.0
    ));
}

pub(super) fn show(ui: &mut egui::Ui, win: &mut SiteBuilder) {
    let p = crate::theme::ui_palette();
    ui.horizontal(|ui| {
        ui.label("Shift");
        ui.add(
            kit::NumberField::new(&mut win.shift_h)
                .range(0.5..=24.0)
                .step(0.25)
                .unit("h")
                .width(72.0),
        );
    });
    let t = run(win);
    if t.stations.is_empty() {
        ui.label("No product or fluid links yet. Join the outlet of one machine to the inlet of the next.");
        return;
    }
    for (unit, total) in &t.delivered {
        let name = match unit {
            novo_site::report::throughput::Unit::Items => "items",
            novo_site::report::throughput::Unit::Litres => "litres",
        };
        ui.label(
            egui::RichText::new(format!(
                "Delivered in {:.1} h: {total:.0} {name}",
                t.shift_min / 60.0
            ))
            .strong(),
        );
    }
    for id in &t.bottlenecks {
        if let Some(s) = t.stations.iter().find(|s| s.instance == *id) {
            let gain = t
                .gains
                .iter()
                .find(|g| g.instance == *id)
                .map_or(0.0, |g| g.percent);
            ui.colored_label(
                p.warning,
                format!(
                    "Bottleneck: {} {}, the station working or broken the most ({:.0} % of the time). 10 % faster gives the line {gain:+.1} %.",
                    s.tag,
                    s.name,
                    (s.shares.working + s.shares.down) * 100.0
                ),
            );
            // Gains are sorted, the largest first.
            if let Some(best) = t.gains.first()
                && best.percent > gain + 0.5
                && let Some(b) = t.stations.iter().find(|s| s.instance == best.instance)
            {
                ui.label(format!(
                    "10 % faster on {} {} would give more: {:+.1} %.",
                    b.tag, b.name, best.percent
                ));
            }
        }
    }
    let mut changed: Vec<(novo_site::model::InstanceId, &str, f64)> = Vec::new();
    egui::Grid::new("site_throughput")
        .striped(true)
        .show(ui, |ui| {
            for h in [
                "Station",
                "Time",
                "Output",
                "Speed",
                "Available",
                "Repair",
                "Buffer",
                "+10 %",
            ] {
                ui.label(egui::RichText::new(h).strong());
            }
            ui.end_row();
            for s in &t.stations {
                ui.label(format!("{} {}", s.tag, s.name));
                bar(ui, s.shares);
                ui.label(format!(
                    "{:.1} of {:.1} {}",
                    s.output,
                    s.rate,
                    s.unit.per_min()
                ));
                let now = Settings::of(&win.site, s.instance);
                for (key, value, lo, hi, suffix) in [
                    (RATE_SCALE, now.speed_percent, 10.0, 300.0, " %"),
                    (AVAILABILITY, now.availability_percent, 50.0, 100.0, " %"),
                    (REPAIR, now.repair_min, 0.5, 600.0, " min"),
                    (BUFFER, now.buffer_min, 0.1, 600.0, " min"),
                ] {
                    let mut v = value;
                    if ui
                        .add(
                            kit::NumberField::new(&mut v)
                                .range(lo..=hi)
                                .step(0.5)
                                .decimals(1)
                                .unit(suffix.trim())
                                .width(72.0),
                        )
                        .changed()
                    {
                        changed.push((s.instance, key, v));
                    }
                }
                let gain = t.gains.iter().find(|g| g.instance == s.instance);
                ui.label(gain.map_or(String::new(), |g| format!("{:+.1} %", g.percent)));
                ui.end_row();
            }
        });
    ui.horizontal(|ui| {
        for (colour, what) in [
            (p.success, "working"),
            (p.warning, "starved"),
            (p.info, "blocked"),
            (p.error, "broken"),
        ] {
            ui.colored_label(colour, what);
        }
    });
    if !t.unrated.is_empty() {
        let names: Vec<&str> = t
            .unrated
            .iter()
            .filter_map(|i| win.site.instances.get(i))
            .map(|i| i.name.as_str())
            .collect();
        ui.colored_label(
            p.warning,
            format!("Left out, no rate known: {}", names.join(", ")),
        );
    }
    ui.label(
        egui::RichText::new(
            "A planning model: nameplate rates, random stoppages from a fixed seed, buffers as entered. No changeovers, scrap or shift breaks.",
        )
        .color(p.text_secondary),
    );
    if !changed.is_empty() {
        for (id, key, v) in changed {
            if let Ok(i) = win.site.instance_mut(id) {
                i.wizard.insert(key.to_string(), format!("{v:.1}"));
            }
        }
        win.changed();
    }
}
