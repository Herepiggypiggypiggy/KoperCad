//! The Measure card: the quantity, the two leads and what the meter shows.

use eframe::egui;
use novo_sim::measure::Quantity;

use super::super::NovoApp;
use super::super::panel::{Panel, Side};

enum Action {
    Close,
    Set(Quantity),
    Clear,
    Prove,
    Supply(bool),
}

const QUANTITIES: [(Quantity, &str, &str); 3] = [
    (Quantity::Voltage, "Voltage", "live.measure.voltage"),
    (
        Quantity::Resistance,
        "Resistance",
        "live.measure.resistance",
    ),
    (Quantity::Current, "Current", "live.measure.current"),
];

impl NovoApp {
    /// The Measure card over the live view, when the tool is on.
    pub(in crate::app) fn measure_card(&mut self, ctx: &egui::Context, canvas: egui::Rect) {
        if !self.wb.live.on || !self.wb.live.measure.on {
            return;
        }
        let Some(doc) = self.backend.document() else {
            return;
        };
        let project = doc.project();
        self.wb.live.measure_update(project);
        let m = &self.wb.live.measure;
        let quantity = m.quantity;
        let names: [Option<String>; 2] =
            [0, 1].map(|i| m.probes[i].as_ref().map(|p| p.name.clone()));
        let reading = m.reading.clone();
        let rotation = m.rotation.clone();
        let live_warning = m.live_warning.clone();
        let history: Vec<String> = m.history().map(str::to_owned).collect();
        let two = m.needs() == 2;
        let mut actions = Vec::new();
        let mut anchors: Vec<(&'static str, egui::Response, &'static str)> = Vec::new();
        let supply_off = self.wb.live.defects.supply_off();
        let shown = Panel::new("measure_card", "Measure", canvas, Side::Right, 300.0)
            .top(10.0)
            .fixed_open()
            .fit()
            .dockable()
            .scrolls()
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.small_button("× Close").clicked() {
                        actions.push(Action::Close);
                    }
                    ui.weak("Multimeter on the live circuit");
                });
                ui.horizontal(|ui| {
                    for (q, label, id) in QUANTITIES {
                        let response = ui.selectable_label(quantity == q, label);
                        if response.clicked() {
                            actions.push(Action::Set(q));
                        }
                        anchors.push((id, response, label));
                    }
                });
                ui.horizontal(|ui| {
                    let switch = ui
                        .small_button(if supply_off { "Supply on" } else { "Supply off" })
                        .on_hover_text(
                            "The incoming supply, ahead of the drawing: off isolates everything it feeds, as a main switch does",
                        );
                    if switch.clicked() {
                        actions.push(Action::Supply(!supply_off));
                    }
                    anchors.push(("live.supply", switch, "Supply off"));
                    let proving = ui.small_button("Test on proving unit").on_hover_text(
                        "Puts the meter on a known source, to show that it works before and after a dead test",
                    );
                    if proving.clicked() {
                        actions.push(Action::Prove);
                    }
                    anchors.push(("live.measure.proving", proving, "Test on proving unit"));
                });
                if supply_off {
                    ui.label(egui::RichText::new("The incoming supply is off.").strong());
                    ui.add(egui::Label::new(egui::RichText::new(
                        "Every source in the drawing is off here, a second supply or a battery too. In a real installation, isolate each source.",
                    ).weak()).wrap());
                }
                ui.separator();
                if let Some(warning) = &live_warning {
                    let colour = ui.visuals().error_fg_color;
                    let text = egui::RichText::new(warning).strong().color(colour);
                    ui.add(egui::Label::new(text).wrap());
                }
                if let Some(line) = &rotation {
                    // First, so that a short card still shows it.
                    ui.add(egui::Label::new(egui::RichText::new(line).strong()).wrap());
                }
                match &reading {
                    Some(r) => {
                        ui.label(egui::RichText::new(&r.text).monospace().size(24.0).strong());
                        if r.beep {
                            ui.label(egui::RichText::new("Continuity: beeps").strong());
                        }
                        ui.add(egui::Label::new(egui::RichText::new(&r.note).weak().small()).wrap());
                    }
                    None => {
                        let help = if two {
                            "Click a pin of the drawing for the red lead, then another for the black lead."
                        } else {
                            "Click a pin of the conductor to clamp."
                        };
                        ui.add(egui::Label::new(egui::RichText::new(help).weak()).wrap());
                    }
                }
                lead(ui, "Red lead A", names[0].as_deref(), true);
                if two {
                    lead(ui, "Black lead B", names[1].as_deref(), false);
                }
                if quantity == Quantity::Resistance {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(
                                "Read with the supply isolated, as a technician must: the live \
                                 voltage is ignored.",
                            )
                            .weak()
                            .small(),
                        )
                        .wrap(),
                    );
                }
                ui.separator();
                if ui.small_button("Clear leads").clicked() {
                    actions.push(Action::Clear);
                }
                // Every reading stays in reach for the report: a fault's readings are
                // older than the ones that prove the repair (PC2-358). The card
                // scrolls, so the list comes last and the button above it.
                if !history.is_empty() {
                    ui.separator();
                    ui.label(egui::RichText::new("Readings").strong());
                    for line in &history {
                        ui.add(egui::Label::new(egui::RichText::new(line).weak().small()).wrap());
                    }
                }
            });
        if let Some(r) = shown {
            self.anchor("live.measure.card", r.response.rect, "Measure card");
            if std::mem::take(&mut self.wb.live.measure.open_pending) {
                // The card is what the learner asked for: open it and fold the other panes of its
                // stack, as the fold arrow does, so the reading is not rolled up under the Live card.
                super::super::panel_dock::open_exclusive(ctx, "measure_card");
                super::super::panel_dock::grow_to(ctx, "measure_card", 260.0);
            }
        }
        for (id, response, label) in anchors {
            self.anchor_response(id, &response, label);
        }
        for action in actions {
            match action {
                Action::Close => self.wb.live.measure.on = false,
                Action::Set(q) => self.wb.live.measure.set_quantity(q),
                Action::Clear => self.wb.live.measure.clear_probes(),
                Action::Supply(off) => {
                    self.wb.live.defects.set_supply_off(off);
                    if !off {
                        self.wb.live.measure.mark_supply_on();
                    }
                    self.learn_event(novo_learn::Event::Clicked("live.supply".to_owned()));
                }
                Action::Prove => {
                    let off = self.wb.live.defects.supply_off();
                    self.wb.live.measure.prove(off);
                    self.learn_event(novo_learn::Event::Clicked(
                        "live.measure.proving".to_owned(),
                    ));
                }
            }
        }
    }
}

/// One lead's line: its colour, the name and the pin it is on.
fn lead(ui: &mut egui::Ui, label: &str, pin: Option<&str>, red: bool) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
        let colour = if red {
            novo_theme::data::PROBE_RED
        } else {
            novo_theme::data::PROBE_BLACK
        };
        ui.painter().circle(
            rect.center(),
            5.0,
            colour,
            egui::Stroke::new(1.0, ui.visuals().text_color()),
        );
        ui.label(label);
        match pin {
            Some(pin) => {
                ui.label(egui::RichText::new(pin).monospace().strong());
            }
            None => {
                ui.weak("not placed");
            }
        }
    });
}
