//! The site report window: the load balance, cable schedule, single-line diagram and
//! throughput of the site.
//! The numbers come from `novo_site::report`; this only shows them and saves them as CSV.

use eframe::egui;
use novo_site::model::Severity;
use novo_site::report::cables::{self, Purpose, Schedule};
use novo_site::report::load::{self, LoadBalance, load_balance};
use novo_site::report::sld::{self, Anchor, Diagram};

use super::SiteBuilder;
use crate::app::NovoApp;

/// The pages of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(in crate::app) enum Tab {
    #[default]
    Loads,
    Cables,
    SingleLine,
    Throughput,
    Energy,
    Cost,
    Io,
    Network,
    Causes,
    Sheets,
    Faults,
    Variants,
    Gaps,
}

const TABS: [(Tab, &str); 13] = [
    (Tab::Loads, "Load balance"),
    (Tab::Cables, "Cable schedule"),
    (Tab::SingleLine, "Single line"),
    (Tab::Throughput, "Throughput"),
    (Tab::Energy, "Energy"),
    (Tab::Cost, "Cost"),
    (Tab::Io, "I/O list"),
    (Tab::Network, "Bus layout"),
    (Tab::Causes, "Cause and effect"),
    (Tab::Sheets, "Test sheets"),
    (Tab::Faults, "What if"),
    (Tab::Variants, "Variants"),
    (Tab::Gaps, "Wire the gaps"),
];

/// Draws the window. Returns a file name and CSV text when the user asks to save.
pub(super) fn window(ctx: &egui::Context, win: &mut SiteBuilder) -> Option<(String, String)> {
    let mut tab = win.report?;
    let mut open = true;
    let mut save = None;
    let balance = load_balance(&win.site, &win.ratings);
    crate::app::panel::dialog(ctx, "Site report", [880.0, 540.0])
        .id(egui::Id::new("site_report_window"))
        .open(crate::app::panel::esc(ctx, &mut open))
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (t, label) in TABS {
                    ui.selectable_value(&mut tab, t, label);
                }
                ui.separator();
                if ui
                    .button("Save site dossier…")
                    .on_hover_text("Every report of the site in one printable page")
                    .clicked()
                {
                    let page = super::dossier::build(win, &balance);
                    save = Some(("site-dossier.html".into(), page));
                }
                ui.menu_button("Save layout drawing", |ui| {
                    if ui.button("DXF for CAD…").clicked() {
                        let text = super::drawing::dxf(&win.site, &win.plan);
                        save = Some(("site-layout.dxf".into(), text));
                        ui.close();
                    }
                    if ui.button("SVG picture…").clicked() {
                        let text = super::drawing::svg(&win.site, &win.plan);
                        save = Some(("site-layout.svg".into(), text));
                        ui.close();
                    }
                });
            });
            ui.separator();
            match tab {
                Tab::Cost => {
                    let s = cables::schedule(&win.site, &win.plan, &win.ratings, &balance);
                    egui::ScrollArea::both()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if let Some(file) = super::cost::show(ui, win, &s) {
                                save = Some(file);
                            }
                        });
                }
                Tab::Io | Tab::Network => {
                    let s = cables::schedule(&win.site, &win.plan, &win.ratings, &balance);
                    egui::ScrollArea::both()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let file = if tab == Tab::Io {
                                super::io::list(ui, win, &s)
                            } else {
                                super::io::network(ui, win, &s)
                            };
                            save = file.or(save.take());
                        });
                }
                Tab::Causes => {
                    egui::ScrollArea::both()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if let Some(file) = super::causes::show(ui, win) {
                                save = Some(file);
                            }
                        });
                }
                Tab::Sheets => {
                    let s = cables::schedule(&win.site, &win.plan, &win.ratings, &balance);
                    egui::ScrollArea::both()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if let Some(file) = super::commissioning::show(ui, win, &s) {
                                save = Some(file);
                            }
                        });
                }
                Tab::Faults => {
                    egui::ScrollArea::both()
                        .auto_shrink([false, false])
                        .show(ui, |ui| super::faults::show(ui, win));
                }
                Tab::Variants => {
                    let s = cables::schedule(&win.site, &win.plan, &win.ratings, &balance);
                    egui::ScrollArea::both()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if let Some(file) = super::compare::show(ui, win, &balance, &s) {
                                save = Some(file);
                            }
                        });
                }
                Tab::Gaps => {
                    egui::ScrollArea::both()
                        .auto_shrink([false, false])
                        .show(ui, |ui| super::autowire::show(ui, win));
                }
                Tab::Energy => {
                    egui::ScrollArea::both()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if let Some(file) = super::energy::show(ui, win) {
                                save = Some(file);
                            }
                        });
                }
                Tab::Throughput => {
                    egui::ScrollArea::both()
                        .auto_shrink([false, false])
                        .show(ui, |ui| super::throughput::show(ui, win));
                }
                Tab::Loads => {
                    if ui.button("Save load balance as CSV…").clicked() {
                        save = Some(("load-balance.csv".into(), load::to_csv(&balance)));
                    }
                    egui::ScrollArea::both()
                        .auto_shrink([false, false])
                        .show(ui, |ui| loads(ui, win, &balance));
                }
                Tab::Cables => {
                    let s = cables::schedule(&win.site, &win.plan, &win.ratings, &balance);
                    if ui.button("Save cable schedule as CSV…").clicked() {
                        save = Some(("cable-schedule.csv".into(), cables::to_csv(&s)));
                    }
                    egui::ScrollArea::both()
                        .auto_shrink([false, false])
                        .show(ui, |ui| schedule(ui, &s));
                }
                Tab::SingleLine => {
                    let s = cables::schedule(&win.site, &win.plan, &win.ratings, &balance);
                    let d = sld::diagram(&win.site, &balance, &s);
                    if ui.button("Save single-line diagram as SVG…").clicked() {
                        save = Some(("site-single-line.svg".into(), d.to_svg()));
                    }
                    egui::ScrollArea::both()
                        .auto_shrink([false, false])
                        .show(ui, |ui| single_line(ui, &d));
                }
            }
        });
    win.report = open.then_some(tab);
    save
}

fn loads(ui: &mut egui::Ui, win: &SiteBuilder, b: &LoadBalance) {
    let p = crate::theme::ui_palette();
    let volts = win.site.supply.voltage_v.value;
    ui.label(
        egui::RichText::new(format!(
            "Site demand: {:.1} kVA, {:.0} A at {volts:.0} V",
            b.site_kva, b.site_a
        ))
        .strong(),
    );
    match b.transformer_share {
        Some(s) => ui.label(format!("Transformer used: {:.0} %", s * 100.0)),
        None => ui.label("Transformer size not entered."),
    };
    for n in &b.notes {
        let colour = match n.severity {
            Severity::Error => p.error,
            Severity::Warning => p.warning,
            Severity::Info => p.text_secondary,
        };
        ui.colored_label(colour, &n.message);
    }
    if !b.unfed.is_empty() {
        let names: Vec<&str> = b
            .unfed
            .iter()
            .filter_map(|i| win.site.instances.get(i))
            .map(|i| i.name.as_str())
            .collect();
        ui.colored_label(p.warning, format!("Without a feeder: {}", names.join(", ")));
    }
    if b.boards.is_empty() {
        ui.label("No machine on this site feeds another. Place a distribution board and link its outgoing feeders.");
    }
    for board in &b.boards {
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(format!(
                "{} {}: {:.1} kVA, {:.0} A incoming",
                board.tag, board.name, board.demand_kva, board.incomer_a
            ))
            .strong(),
        );
        for f in &board.feeders {
            ui.label(format!(
                "{}: {:.1} A of {:.0} A ({:.0} %), {:.1} A while the largest load starts",
                f.name,
                f.demand_a,
                f.capacity_a,
                f.utilisation() * 100.0,
                f.start_a
            ));
            egui::Grid::new(("loads", board.instance.0, &f.port))
                .striped(true)
                .show(ui, |ui| {
                    for l in &f.loads {
                        ui.label(&l.tag);
                        ui.label(&l.name);
                        ui.label(format!("{:.1} A", l.rated_a));
                        ui.label(format!("together {:.0} %", l.simultaneity * 100.0));
                        ui.end_row();
                    }
                });
        }
    }
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new(
            "Planning values from the machine descriptors. Power supply losses and power factor are not counted.",
        )
        .color(p.text_secondary),
    );
}

fn schedule(ui: &mut egui::Ui, s: &Schedule) {
    let p = crate::theme::ui_palette();
    ui.label(
        egui::RichText::new(format!(
            "{} cables, {:.0} m in total. Sizes are proposals: copper, PVC, on a tray at 30 °C, voltage drop up to {:.0} %.",
            s.cables.len(),
            s.total_m(),
            cables::MAX_DROP_PERCENT
        ))
        .color(p.text_secondary),
    );
    egui::Grid::new("site_cables").striped(true).show(ui, |ui| {
        for h in [
            "Cable", "Purpose", "From", "To", "Size", "Length", "Load", "Drop", "Remark",
        ] {
            ui.label(egui::RichText::new(h).strong());
        }
        ui.end_row();
        for c in &s.cables {
            ui.label(&c.number);
            ui.label(c.purpose.label());
            ui.label(&c.from_tag);
            ui.label(&c.to_tag);
            ui.label(c.size());
            ui.label(match c.length_m {
                Some(m) if c.straight => format!("{m:.0} m straight"),
                Some(m) => format!("{m:.0} m"),
                None => "–".into(),
            });
            ui.label(match (c.purpose, c.design_a) {
                (Purpose::Power, Some(a)) => format!("{a:.1} A"),
                _ => String::new(),
            });
            ui.label(
                c.drop_percent
                    .map_or(String::new(), |d| format!("{d:.1} %")),
            );
            ui.label(&c.remark);
            ui.end_row();
        }
    });
    ui.add_space(8.0);
    ui.label(egui::RichText::new("Metres per size").strong());
    for (size, m) in s.metres_by_size() {
        ui.label(format!("{size}: {m:.0} m"));
    }
    if !s.pipes.is_empty() {
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Pipes and product transfers").strong());
        egui::Grid::new("site_pipes").striped(true).show(ui, |ui| {
            for pipe in &s.pipes {
                ui.label(&pipe.from_tag);
                ui.label(&pipe.to_tag);
                ui.label(&pipe.medium);
                ui.label(pipe.dn_mm.map_or(String::new(), |d| format!("DN{d:.0}")));
                ui.label(pipe.length_m.map_or(String::new(), |m| format!("{m:.0} m")));
                ui.end_row();
            }
        });
    }
}

/// Paints the diagram, as large as the pane is wide but never so small that it cannot be read.
fn single_line(ui: &mut egui::Ui, d: &Diagram) {
    let p = crate::theme::ui_palette();
    let k = (ui.available_width() / d.width as f32).clamp(2.6, 4.0);
    let size = egui::Vec2::new(d.width as f32 * k, d.height as f32 * k);
    let (resp, painter) = ui.allocate_painter(size, egui::Sense::hover());
    let o = resp.rect.min;
    let at = |x: f64, y: f64| o + egui::Vec2::new(x as f32 * k, y as f32 * k);
    let stroke = egui::Stroke::new(1.0, p.text_primary);
    for (a, b) in &d.lines {
        painter.line_segment([at(a.0, a.1), at(b.0, b.1)], stroke);
    }
    for (x, y, w, h) in &d.boxes {
        painter.rect_stroke(
            egui::Rect::from_min_max(at(*x, *y), at(x + w, y + h)),
            0.0,
            stroke,
            egui::StrokeKind::Middle,
        );
    }
    for (x, y, r) in &d.circles {
        painter.circle_stroke(at(*x, *y), *r as f32 * k, stroke);
    }
    for t in &d.texts {
        let align = match t.anchor {
            Anchor::Start => egui::Align2::LEFT_BOTTOM,
            Anchor::Middle => egui::Align2::CENTER_BOTTOM,
        };
        painter.text(
            at(t.x, t.y),
            align,
            &t.text,
            egui::FontId::proportional((t.size as f32 * k).max(9.0)),
            if t.warn { p.warning } else { p.text_primary },
        );
    }
}

impl NovoApp {
    /// Asks where to save a site report and writes it; returns the line to show.
    pub(super) fn save_site_file(&mut self, name: &str, text: &str) -> String {
        let Some(path) = crate::dialogs::FileDialog::new()
            .set_title("Save the site report")
            .add_filter(
                if name.ends_with(".svg") {
                    "SVG drawing"
                } else if name.ends_with(".dxf") {
                    "DXF drawing"
                } else if name.ends_with(".html") {
                    "Web page"
                } else {
                    "CSV"
                },
                &[name.rsplit('.').next().unwrap_or("csv")],
            )
            .set_file_name(name)
            .save_file()
        else {
            return "Nothing saved".into();
        };
        match std::fs::write(&path, text) {
            Ok(()) => format!("Saved {}", path.display()),
            Err(e) => format!("Could not save {}: {e}", path.display()),
        }
    }
}
