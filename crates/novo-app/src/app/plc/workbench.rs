//! The PLC workbench: one place for PLC work (handoff/kits/plc-suite-plan.md). A new cabinet is
//! designed with presets and a live preview; a project with cards shows what it has and leads
//! on to hardware, wiring, program, test and documents.

use eframe::egui;
use novo_examples::lineup::{PlcStation, SignalGroup, SignalKind, StationPlan};
use novo_theme::kit::{NumberField, integer_field_sized};

use crate::app::NovoApp;

/// The signal kinds a person can choose, with their words.
const KINDS: &[(SignalKind, &str)] = &[
    (SignalKind::DiNo, "Input, closes"),
    (SignalKind::DiNc, "Input, opens"),
    (SignalKind::DqValve, "Output, valve"),
    (SignalKind::DqRelay, "Output, relay"),
    (SignalKind::DqLamp, "Output, lamp"),
    (SignalKind::AiTransmitter, "Analog in, 4-20 mA"),
    (SignalKind::AoTerminals, "Analog out"),
];

type Row = (&'static str, SignalKind, usize);

/// Ready signal lists: a name, what it is, and the signals.
pub(crate) const PRESETS: &[(&str, &str, &[Row])] = &[
    (
        "Pump station",
        "Two pumps, level floats and a level transmitter",
        &[
            ("Pump run feedback", SignalKind::DiNo, 2),
            ("Pump motor protection", SignalKind::DiNc, 2),
            ("Level float", SignalKind::DiNc, 3),
            ("Pump contactor", SignalKind::DqRelay, 2),
            ("Alarm lamp", SignalKind::DqLamp, 1),
            ("Level", SignalKind::AiTransmitter, 1),
            ("Pressure", SignalKind::AiTransmitter, 1),
        ],
    ),
    (
        "Conveyor section",
        "Three belts with sensors, stops and contactors",
        &[
            ("Product sensor", SignalKind::DiNo, 9),
            ("Emergency stop status", SignalKind::DiNc, 2),
            ("Belt contactor", SignalKind::DqRelay, 3),
            ("Stopper valve", SignalKind::DqValve, 2),
            ("Stack light", SignalKind::DqLamp, 3),
        ],
    ),
    (
        "Mixing tank",
        "Fill, mix, heat and drain with level and temperature",
        &[
            ("Valve position", SignalKind::DiNo, 6),
            ("Lid closed", SignalKind::DiNc, 1),
            ("Fill and drain valve", SignalKind::DqValve, 4),
            ("Mixer contactor", SignalKind::DqRelay, 1),
            ("Heater contactor", SignalKind::DqRelay, 1),
            ("Level", SignalKind::AiTransmitter, 1),
            ("Temperature", SignalKind::AiTransmitter, 2),
            ("Heater setpoint", SignalKind::AoTerminals, 1),
        ],
    ),
    (
        "Air handling unit",
        "Two fans, dampers, filters and a heating coil",
        &[
            ("Filter pressure switch", SignalKind::DiNc, 2),
            ("Fan running", SignalKind::DiNo, 2),
            ("Frost protection", SignalKind::DiNc, 1),
            ("Damper actuator", SignalKind::DqRelay, 2),
            ("Fan start", SignalKind::DqRelay, 2),
            ("Air temperature", SignalKind::AiTransmitter, 3),
            ("Fan speed reference", SignalKind::AoTerminals, 2),
        ],
    ),
    (
        "Packaging machine",
        "Indexing table, pushers, guards and a sealer",
        &[
            ("Cylinder end switch", SignalKind::DiNo, 8),
            ("Guard switch", SignalKind::DiNc, 3),
            ("Product sensor", SignalKind::DiNo, 4),
            ("Cylinder valve", SignalKind::DqValve, 8),
            ("Sealer and drive", SignalKind::DqRelay, 3),
            ("Stack light", SignalKind::DqLamp, 3),
            ("Sealer temperature", SignalKind::AiTransmitter, 2),
        ],
    ),
    (
        "Test rig",
        "Loads switched in turn with analog readings",
        &[
            ("Operator button", SignalKind::DiNo, 4),
            ("Load relay", SignalKind::DqRelay, 8),
            ("Pilot lamp", SignalKind::DqLamp, 4),
            ("Current reading", SignalKind::AiTransmitter, 4),
            ("Voltage reference", SignalKind::AoTerminals, 2),
        ],
    ),
    (
        "Pumping pit",
        "One pump with floats and a high-level alarm",
        &[
            ("Level float", SignalKind::DiNo, 3),
            ("High level float", SignalKind::DiNc, 1),
            ("Pump contactor", SignalKind::DqRelay, 1),
            ("Alarm horn", SignalKind::DqLamp, 1),
        ],
    ),
];

/// What the workbench is designing.
#[derive(Debug, Clone)]
pub(crate) struct Design {
    pub(crate) preset: &'static str,
    pub(crate) rows: Vec<SignalGroup>,
    pub(crate) spare_percent: f64,
    pub(crate) di: u16,
    pub(crate) dq: u16,
    pub(crate) ai: u16,
    pub(crate) ao: u16,
    pub(crate) short_circuit_ka: f64,
    pub(crate) remote_cable_m: f64,
}

impl Design {
    /// The design with a preset's signals; an unknown name gives the first preset.
    pub(crate) fn preset(name: &str) -> Design {
        let (name, _, rows) = PRESETS.iter().find(|p| p.0 == name).unwrap_or(&PRESETS[0]);
        let station = PlcStation::default();
        Design {
            preset: name,
            rows: rows
                .iter()
                .map(|&(name, kind, count)| SignalGroup {
                    name: name.to_owned(),
                    kind,
                    count,
                    node: String::new(),
                })
                .collect(),
            spare_percent: station.spare_percent,
            di: station.di_per_card,
            dq: station.dq_per_card,
            ai: station.ai_per_card,
            ao: station.ao_per_card,
            short_circuit_ka: station.short_circuit_ka,
            remote_cable_m: station.remote_cable_m,
        }
    }

    pub(crate) fn station(&self) -> PlcStation {
        PlcStation {
            name: format!("{} PLC cabinet", self.preset),
            id: "plc-station".into(),
            short_circuit_ka: self.short_circuit_ka,
            spare_percent: self.spare_percent,
            di_per_card: self.di,
            dq_per_card: self.dq,
            ai_per_card: self.ai,
            ao_per_card: self.ao,
            remote_cable_m: self.remote_cable_m,
            groups: self.rows.clone(),
            ..PlcStation::default()
        }
    }
}

/// What a project with PLC cards already has.
struct Have {
    cards: usize,
    channels: usize,
    spare: usize,
    signals: usize,
    safety: usize,
    program: bool,
}

#[derive(Default)]
pub(crate) struct Workbench {
    pub(crate) open: bool,
    pub(crate) design: Option<Design>,
    /// Shows the design form although the project already has cards.
    pub(crate) designing: bool,
}

/// What a button of the workbench asks the program to do.
enum Ask {
    Create,
    Preset(&'static str),
    New,
    Back,
    Command(&'static str),
    Report(&'static str),
}

/// The pieces of the rack as drawn in the preview: `(label, caption)`.
fn rack(plan: &StationPlan) -> Vec<(String, String)> {
    let mut out = vec![
        ("PSU".to_owned(), format!("{} A", plan.psu_a)),
        ("CPU".to_owned(), "A1".to_owned()),
    ];
    out.extend(plan.cards.iter().map(|c| (c.layout.clone(), c.tag.clone())));
    out
}

/// Draws the modules on their rail, wrapping onto more rails when the pane is narrow.
fn draw_rack(ui: &mut egui::Ui, modules: &[(String, String)]) {
    const W: f32 = 46.0;
    const H: f32 = 84.0;
    let per_rail = ((ui.available_width() / (W + 3.0)) as usize).max(1);
    let visuals = ui.visuals().clone();
    for chunk in modules.chunks(per_rail) {
        let size = egui::vec2(chunk.len() as f32 * (W + 3.0), H + 8.0);
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let painter = ui.painter_at(rect);
        let stroke = visuals.widgets.noninteractive.fg_stroke;
        let rail_y = rect.top() + H * 0.5;
        painter.hline(
            rect.x_range(),
            rail_y,
            visuals.widgets.noninteractive.bg_stroke,
        );
        for (i, (label, caption)) in chunk.iter().enumerate() {
            let body = egui::Rect::from_min_size(
                rect.min + egui::vec2(i as f32 * (W + 3.0), 0.0),
                egui::vec2(W, H),
            );
            painter.rect(
                body,
                2.0,
                visuals.faint_bg_color,
                visuals.widgets.noninteractive.bg_stroke,
                egui::StrokeKind::Inside,
            );
            // Terminal screws top and bottom, so a module reads as a module.
            for dx in [0.25, 0.5, 0.75] {
                for y in [body.top() + 7.0, body.bottom() - 7.0] {
                    painter.circle_stroke(egui::pos2(body.left() + W * dx, y), 2.0, stroke);
                }
            }
            let font = egui::FontId::proportional(11.0);
            painter.text(
                body.center() - egui::vec2(0.0, 8.0),
                egui::Align2::CENTER_CENTER,
                label,
                font.clone(),
                visuals.strong_text_color(),
            );
            painter.text(
                body.center() + egui::vec2(0.0, 10.0),
                egui::Align2::CENTER_CENTER,
                caption,
                font,
                visuals.weak_text_color(),
            );
        }
    }
}

fn number(ui: &mut egui::Ui, label: &str, value: &mut f64, unit: &str, range: (f64, f64)) {
    ui.label(label);
    ui.add(
        NumberField::new(value)
            .unit(unit)
            .range(range.0..=range.1)
            .width(70.0),
    );
    ui.end_row();
}

fn choice(ui: &mut egui::Ui, label: &str, value: &mut u16, options: &[u16]) {
    ui.label(label);
    ui.horizontal(|ui| {
        for &n in options {
            ui.selectable_value(value, n, format!("{n} ch"));
        }
    });
    ui.end_row();
}

/// The signal table and card choices.
fn form(ui: &mut egui::Ui, design: &mut Design, ask: &mut Option<Ask>) {
    ui.strong("1. Start from");
    ui.horizontal_wrapped(|ui| {
        for (name, what, _) in PRESETS {
            if ui
                .selectable_label(design.preset == *name, *name)
                .on_hover_text(*what)
                .clicked()
            {
                *ask = Some(Ask::Preset(name));
            }
        }
    });
    ui.add_space(6.0);
    ui.strong("2. Signals");
    let mut remove = None;
    egui::Grid::new("plc_workbench_signals")
        .num_columns(5)
        .spacing([6.0, 4.0])
        .show(ui, |ui| {
            ui.weak("Name");
            ui.weak("Kind");
            ui.weak("Count");
            ui.weak("Remote node");
            ui.end_row();
            for (i, row) in design.rows.iter_mut().enumerate() {
                ui.add_sized([150.0, 20.0], egui::TextEdit::singleline(&mut row.name));
                novo_theme::kit::dropdown_of_sized(
                    ui,
                    ("plc_workbench_kind", i),
                    &mut row.kind,
                    KINDS,
                    130.0,
                );
                let mut count = u32::try_from(row.count).unwrap_or(1);
                integer_field_sized(ui, &mut count, "", 1..=256, Some(46.0));
                row.count = count as usize;
                ui.add_sized([60.0, 20.0], egui::TextEdit::singleline(&mut row.node));
                if ui
                    .small_button("x")
                    .on_hover_text("Remove this row")
                    .clicked()
                {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
    if let Some(i) = remove {
        design.rows.remove(i);
    }
    if ui.button("Add signal row").clicked() {
        design.rows.push(SignalGroup {
            name: format!("Signal {}", design.rows.len() + 1),
            kind: SignalKind::DiNo,
            count: 1,
            node: String::new(),
        });
    }
    ui.add_space(6.0);
    ui.strong("3. Cards and supply");
    egui::Grid::new("plc_workbench_cards")
        .num_columns(2)
        .spacing([8.0, 4.0])
        .show(ui, |ui| {
            choice(ui, "Digital inputs", &mut design.di, &[8, 16, 32]);
            choice(ui, "Digital outputs", &mut design.dq, &[8, 16, 32]);
            choice(ui, "Analog inputs", &mut design.ai, &[2, 4, 8]);
            choice(ui, "Analog outputs", &mut design.ao, &[2, 4]);
            number(
                ui,
                "Spare channels",
                &mut design.spare_percent,
                "%",
                (0.0, 100.0),
            );
            number(
                ui,
                "Short-circuit current",
                &mut design.short_circuit_ka,
                "kA",
                (1.0, 100.0),
            );
            number(
                ui,
                "Cable to remote nodes",
                &mut design.remote_cable_m,
                "m",
                (1.0, 100.0),
            );
        });
}

/// The live preview: what Create would make.
fn preview(ui: &mut egui::Ui, design: &Design, ask: &mut Option<Ask>) {
    ui.strong("Preview");
    match design.station().plan() {
        Ok(plan) => {
            draw_rack(ui, &rack(&plan));
            // The button sits above the details, so it is on screen without scrolling.
            if ui.button("Create PLC cabinet").clicked() {
                *ask = Some(Ask::Create);
            }
            ui.weak("Creates a new project: supply pages, pages for the channels, field devices, terminals and a sized cabinet.");
            let signals: usize = design.rows.iter().map(|r| r.count).sum();
            let spare: usize = plan.cards.iter().map(|c| c.spares).sum();
            ui.label(format!(
                "{signals} signals on {} cards, {spare} spare channels",
                plan.cards.len()
            ));
            ui.label(format!(
                "24 V load {:.1} A, supply {} A (estimate)",
                plan.load_a, plan.psu_a
            ));
            for (name, load, breaker) in &plan.branches {
                ui.weak(format!("{name}  {load:.1} A on {breaker} A (estimate)"));
            }
            for node in &plan.remotes {
                ui.label(format!(
                    "Remote node {}: {} cards, {:.1} A, {} mm2 cable, {:.1} V drop (estimate)",
                    node.name,
                    node.cards.len(),
                    node.load_a,
                    node.cable_mm2,
                    node.drop_v
                ));
            }
            // The load and breakers are listed above; the other notes add something.
            for note in plan
                .notes
                .iter()
                .filter(|n| !n.starts_with("24 V load") && !n.starts_with("Branch breakers"))
            {
                ui.weak(note);
            }
        }
        Err(e) => {
            ui.colored_label(ui.visuals().warn_fg_color, e.to_string());
            ui.add_enabled(false, egui::Button::new("Create PLC cabinet"));
        }
    }
}

/// What an existing project has, with the next step for each part.
fn summary(ui: &mut egui::Ui, have: &Have, ask: &mut Option<Ask>) {
    ui.label(format!(
        "{} cards, {} channels, {} wired signals, {} spare",
        have.cards, have.channels, have.signals, have.spare
    ));
    if have.safety > 0 {
        ui.label(format!("{} safety cards", have.safety));
    }
    ui.add_space(4.0);
    type Step = (&'static str, bool, &'static str, Ask);
    let steps: [Step; 6] = [
        ("Signals", have.signals > 0, "I/O list", Ask::Report("io")),
        (
            "Hardware",
            have.cards > 0,
            "Cards and addresses",
            Ask::Command("plc.overview"),
        ),
        (
            "Wiring",
            have.signals > 0,
            "Terminals",
            Ask::Report("terminals"),
        ),
        (
            "Program",
            have.program,
            "Open the virtual PLC",
            Ask::Command("sim.plc_program"),
        ),
        (
            "Test",
            false,
            "Training plants",
            Ask::Command("sim.training_plant"),
        ),
        ("Documents", false, "Bill of materials", Ask::Report("bom")),
    ];
    egui::Grid::new("plc_workbench_steps")
        .num_columns(3)
        .spacing([10.0, 6.0])
        .show(ui, |ui| {
            for (name, done, button, action) in steps {
                ui.strong(name);
                ui.weak(if done { "in the project" } else { "to do" });
                if ui.button(button).clicked() {
                    *ask = Some(action);
                }
                ui.end_row();
            }
        });
    ui.add_space(6.0);
    if ui.button("Design a new cabinet").clicked() {
        *ask = Some(Ask::New);
    }
}

impl NovoApp {
    fn plc_have(&self) -> Option<Have> {
        let doc = self.backend.document()?;
        let project = doc.project();
        let cards = novo_plc::cards(project);
        if cards.is_empty() {
            return None;
        }
        let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
        let index = novo_plc::PlcIndex::build(project, library);
        let rows = index.io_rows(project);
        let spare = rows.iter().filter(|r| r.spare).count();
        Some(Have {
            cards: cards.len(),
            channels: rows.len(),
            spare,
            signals: rows.len() - spare,
            safety: cards.iter().filter(|c| c.safe).count(),
            program: self.wb.live.plc.has_program(),
        })
    }

    pub(in crate::app) fn plc_workbench_window(&mut self, ctx: &egui::Context) {
        if !self.wb.plc.workbench.open {
            return;
        }
        let have = self.plc_have();
        let mut open = true;
        let mut ask = None;
        let bench = &mut self.wb.plc.workbench;
        let designing = bench.designing || have.is_none();
        let design = bench
            .design
            .get_or_insert_with(|| Design::preset(PRESETS[0].0));
        let screen = ctx.content_rect();
        let wide = screen.width() > 1500.0;
        let width = if wide { 980.0 } else { 900.0 };
        crate::app::panel::dialog(ctx, "PLC workbench", [width, screen.height() - 140.0])
            .id(crate::app::panel::keep_id(
                ctx,
                egui::Id::new("plc_workbench"),
            ))
            .default_pos(egui::pos2(16.0, 56.0))
            .open(crate::app::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Pick a starting list, change the signals and watch the preview. Nothing is made \
until Create. A project with PLC cards shows what it has and what comes next.",
                );
                let height = (screen.height() - 190.0).max(320.0);
                if designing {
                    ui.set_min_height(height);
                }
                egui::ScrollArea::vertical()
                    .max_height(height)
                    .auto_shrink([false, !designing])
                    .show(ui, |ui| {
                        if designing {
                            if have.is_some() && ui.button("Back to this project").clicked() {
                                ask = Some(Ask::Back);
                            }
                            ui.columns(2, |cols| {
                                form(&mut cols[0], design, &mut ask);
                                preview(&mut cols[1], design, &mut ask);
                            });
                        } else if let Some(have) = &have {
                            summary(ui, have, &mut ask);
                        }
                    });
            });
        if !open {
            self.wb.plc.workbench.open = false;
        }
        match ask {
            Some(Ask::Preset(name)) => {
                self.wb.plc.workbench.design = Some(Design::preset(name));
            }
            Some(Ask::New) => self.wb.plc.workbench.designing = true,
            Some(Ask::Back) => self.wb.plc.workbench.designing = false,
            Some(Ask::Create) => {
                if let Some(design) = &self.wb.plc.workbench.design {
                    let station = design.station();
                    self.wb.plc.workbench.designing = false;
                    self.new_plc_station(&station);
                }
            }
            // The workbench closes so that what it opens is not hidden behind it.
            Some(Ask::Command(id)) => {
                self.wb.plc.workbench.open = false;
                self.run_command(ctx, id, None);
            }
            Some(Ask::Report(id)) => {
                self.wb.plc.workbench.open = false;
                self.show_report(id);
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_plans_a_cabinet() {
        for (name, _, _) in PRESETS {
            let design = Design::preset(name);
            assert_eq!(design.preset, *name);
            let plan = design
                .station()
                .plan()
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(!plan.cards.is_empty(), "{name}");
            assert!(rack(&plan).len() >= 3, "{name}");
        }
    }

    #[test]
    fn every_preset_builds_its_drawing() {
        for (name, _, _) in PRESETS {
            Design::preset(name)
                .station()
                .build_spec()
                .unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }
}
