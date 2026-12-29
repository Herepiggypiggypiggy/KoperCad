//! The I/O list and network pages of the site report.

use eframe::egui;
use novo_site::report::cables::Schedule;
use novo_site::report::io::{self, IoReport, io_report};

use super::SiteBuilder;

fn save_button(
    ui: &mut egui::Ui,
    label: &str,
    file: &str,
    text: impl FnOnce() -> String,
) -> Option<(String, String)> {
    ui.button(label)
        .clicked()
        .then(|| (file.to_string(), text()))
}

fn notes(ui: &mut egui::Ui, r: &IoReport) {
    let p = crate::theme::ui_palette();
    for n in &r.notes {
        ui.colored_label(p.warning, n);
    }
}

/// Draws the I/O list. Returns a file to save when asked.
pub(super) fn list(
    ui: &mut egui::Ui,
    win: &SiteBuilder,
    cables: &Schedule,
) -> Option<(String, String)> {
    let p = crate::theme::ui_palette();
    let r = io_report(&win.site, &win.ratings, cables);
    if r.points.is_empty() {
        ui.label(
            "No controller with I/O channels on this site. Place a PLC or a remote I/O station.",
        );
        return None;
    }
    let totals: Vec<String> = r
        .totals()
        .iter()
        .map(|(c, (used, all))| format!("{} {used} of {all}", c.label()))
        .collect();
    ui.label(egui::RichText::new(format!("Channels used: {}", totals.join(", "))).strong());
    ui.label(
        egui::RichText::new("Addresses are a proposal in the order of the stations, to start the controller project from.")
            .color(p.text_secondary),
    );
    notes(ui, &r);
    let save = save_button(ui, "Save I/O list as CSV…", "io-list.csv", || {
        io::io_csv(&r)
    });
    egui::Grid::new("site_io").striped(true).show(ui, |ui| {
        for h in ["Station", "Channel", "Address", "Signal"] {
            ui.label(egui::RichText::new(h).strong());
        }
        ui.end_row();
        for pt in &r.points {
            ui.label(&pt.station_tag);
            ui.label(format!("{} {}", pt.channel.label(), pt.port));
            ui.label(&pt.address);
            if pt.wired_to.is_some() {
                ui.label(&pt.signal);
            } else {
                ui.label(egui::RichText::new("spare").color(p.text_secondary));
            }
            ui.end_row();
        }
    });
    save
}

/// Draws the network layout. Returns a file to save when asked.
pub(super) fn network(
    ui: &mut egui::Ui,
    win: &SiteBuilder,
    cables: &Schedule,
) -> Option<(String, String)> {
    let p = crate::theme::ui_palette();
    let r = io_report(&win.site, &win.ratings, cables);
    if r.stations.is_empty() {
        ui.label("No bus network on this site. Link a PLC's bus port to an operator panel or remote I/O.");
        return None;
    }
    notes(ui, &r);
    let save = save_button(ui, "Save network layout as CSV…", "network.csv", || {
        io::network_csv(&r)
    });
    egui::Grid::new("site_network")
        .striped(true)
        .show(ui, |ui| {
            for h in [
                "Network",
                "Station",
                "Machine",
                "Protocol",
                "IP address",
                "Connected to",
                "Cable",
            ] {
                ui.label(egui::RichText::new(h).strong());
            }
            ui.end_row();
            for s in &r.stations {
                ui.label(&s.network);
                ui.label(if s.master {
                    "master".to_string()
                } else {
                    s.number.to_string()
                });
                ui.label(format!("{} {}", s.tag, s.name));
                ui.label(
                    s.protocol
                        .as_ref()
                        .map(|p| format!("{p:?}").to_uppercase())
                        .unwrap_or_default(),
                );
                ui.label(s.ip.clone().unwrap_or_default());
                let from = s
                    .from
                    .and_then(|(id, _)| r.stations.iter().find(|x| x.instance == id));
                ui.label(from.map_or("", |x| x.tag.as_str()));
                ui.label(
                    s.from
                        .and_then(|(_, m)| m)
                        .map(|m| format!("{m:.0} m"))
                        .unwrap_or_default(),
                );
                ui.end_row();
            }
        });
    ui.label(
        egui::RichText::new("IP addresses are a proposal: one private subnet for each network.")
            .color(p.text_secondary),
    );
    save
}
