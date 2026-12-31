//! The PLC workbench: one place for PLC work (handoff/kits/plc-suite-plan.md). A new cabinet is
//! designed with presets and a live preview; a project with cards shows what it has and leads
//! on to hardware, wiring, program, test and documents.

use eframe::egui;
use novo_examples::lineup::{PlcStation, SignalGroup, SignalKind, StationPlan};
use novo_theme::kit::{self, NumberField, PresetCard, SUITE_STEPS, integer_field_sized};
use novo_theme::widgets::segmented;
use novo_theme::{Palette, space};

use crate::app::NovoApp;
use crate::app::plc::rack::{Edit, MODULE, Marks, RackState, paint_module};
use crate::app::suite::{Pane, pane_width};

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
                    link: None,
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
    /// Problems the PLC checks find, red ones first.
    issues: Vec<(bool, String)>,
}

#[derive(Default)]
pub(crate) struct Workbench {
    pub(crate) open: bool,
    pub(crate) design: Option<Design>,
    /// The step shown: Start, Design, Check, Deliver.
    pub(crate) step: usize,
    picked: usize,
    /// On the Design step of a project with cards: its rack (0) or a new design (1).
    pub(crate) view: usize,
    rack: RackState,
}

impl Workbench {
    /// Another project: what was typed on a card of the old one goes.
    pub(in crate::app) fn forget_project(&mut self) {
        self.rack = RackState::default();
    }

    #[cfg(test)]
    pub(super) fn fill_rack(&mut self, state: RackState) {
        self.rack = state;
    }

    #[cfg(test)]
    pub(super) fn rack_is_empty(&self) -> bool {
        self.rack.is_empty()
    }

    /// Opens on the start cards, or on the documents and next steps of a project that already has
    /// cards.
    pub(in crate::app) fn open_for(&mut self, has_cards: bool) {
        self.open = true;
        self.step = if has_cards { 3 } else { 0 };
        self.view = 0;
    }
}

/// What a button of the workbench asks the program to do.
enum Ask {
    Create,
    Preset(&'static str),
    Command(&'static str),
    Report(&'static str),
    Workbook,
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

/// Draws the modules on their rail inside `rect`, scaled to fit and on as many rails as needed.
fn paint_rack(
    painter: &egui::Painter,
    rect: egui::Rect,
    modules: &[(String, String)],
    p: &Palette,
) {
    const GAP: f32 = 3.0;
    let count = modules.len().max(1);
    let fit = |rails: usize| {
        let per = count.div_ceil(rails);
        (rect.width() / (per as f32 * (MODULE.x + GAP)))
            .min(rect.height() / (rails as f32 * (MODULE.y + 8.0)))
            .min(1.0)
    };
    // Another rail only when it draws them noticeably larger.
    let rails = (2..=4).fold(
        1,
        |best, n| if fit(n) > fit(best) + 0.01 { n } else { best },
    );
    let zoom = fit(rails);
    let per = count.div_ceil(rails);
    for (row, chunk) in modules.chunks(per).enumerate() {
        let top = rect.top() + row as f32 * (MODULE.y + 8.0) * zoom;
        painter.hline(
            rect.x_range(),
            top + MODULE.y * 0.5 * zoom,
            egui::Stroke::new(2.0, p.border_strong),
        );
        for (i, (label, caption)) in chunk.iter().enumerate() {
            let left = rect.left() + i as f32 * (MODULE.x + GAP) * zoom;
            let body = egui::Rect::from_min_size(egui::pos2(left, top), MODULE * zoom);
            paint_module(painter, body, label, caption, Marks::default(), p);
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

/// The facts of a design: signals, cards, spares and the 24 V load.
fn facts(design: &Design, plan: &StationPlan) -> Vec<(String, String)> {
    let signals: usize = design.rows.iter().map(|r| r.count).sum();
    let spare: usize = plan.cards.iter().map(|c| c.spares).sum();
    let mut out = vec![
        ("Signals".to_owned(), signals.to_string()),
        ("Cards".to_owned(), plan.cards.len().to_string()),
        ("Spare channels".to_owned(), spare.to_string()),
        (
            "24 V load".to_owned(),
            format!("{:.1} A (estimate)", plan.load_a),
        ),
        ("Supply".to_owned(), format!("{} A (estimate)", plan.psu_a)),
    ];
    for (name, load, breaker) in &plan.branches {
        out.push(((*name).to_owned(), format!("{load:.1} A on {breaker} A")));
    }
    for node in &plan.remotes {
        out.push((
            format!("Node {}", node.name),
            format!("{} cards, {:.1} V drop", node.cards.len(), node.drop_v),
        ));
    }
    out
}

/// The Start step: one card per preset with the rack it would make.
fn start(ui: &mut egui::Ui, picked: &mut usize, ask: &mut Option<Ask>) {
    let p = Palette::of(ui);
    let used = kit::card_grid(ui, PRESETS.len(), picked, |ui, i, selected| {
        let (name, what, _) = PRESETS[i];
        let plan = Design::preset(name).station().plan().ok();
        let facts: Vec<String> = plan
            .as_ref()
            .map(|p| {
                let signals: usize = Design::preset(name).rows.iter().map(|r| r.count).sum();
                vec![
                    format!("{signals} signals"),
                    format!("{} cards", p.cards.len()),
                ]
            })
            .unwrap_or_default();
        PresetCard::new(name, what)
            .facts(&facts)
            .selected(selected)
            .show(ui, |painter, rect| {
                if let Some(plan) = &plan {
                    paint_rack(painter, rect, &rack(plan), p);
                }
            })
    });
    ui.add_space(space::M);
    let mut chosen = used;
    if ui
        .button(format!(
            "Use {}",
            PRESETS[(*picked).min(PRESETS.len() - 1)].0
        ))
        .clicked()
    {
        chosen = Some(*picked);
    }
    if let Some(i) = chosen {
        *ask = Some(Ask::Preset(PRESETS[i].0));
    }
}

/// The signal table and card choices.
fn form(ui: &mut egui::Ui, design: &mut Design) {
    ui.strong("Signals");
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
            link: None,
        });
    }
    ui.add_space(6.0);
    ui.strong("Cards and supply");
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

/// The design step: the form on the left, what it makes on the right.
fn design_step(ui: &mut egui::Ui, design: &mut Design, ask: &mut Option<Ask>) {
    let p = Palette::of(ui);
    let pane = pane_width(ui.ctx().content_rect().width()).unwrap_or(320.0);
    let height = ui.available_height();
    ui.horizontal_top(|ui| {
        let left = (ui.available_width() - pane - space::L).max(420.0);
        ui.allocate_ui_with_layout(
            egui::vec2(left, height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("plc_workbench_form")
                    .show(ui, |ui| form(ui, design));
            },
        );
        ui.allocate_ui_with_layout(
            egui::vec2(pane, height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_max_width(pane);
                let plan = design.station().plan();
                let listed = plan.as_ref().map(|p| facts(design, p)).unwrap_or_default();
                egui::ScrollArea::vertical()
                    .id_salt("plc_workbench_pane")
                    .show(ui, |ui| {
                let mut view = 0;
                Pane {
                    title: "What you get",
                    views: &["Rack"],
                    view: &mut view,
                    busy: false,
                    facts: &listed,
                }
                .show(
                    ui,
                    |painter, rect| {
                        if let Ok(plan) = &plan {
                            paint_rack(painter, rect, &rack(plan), p);
                        }
                    },
                    |ui| {
                        if let Err(e) = &plan {
                            ui.colored_label(p.warning, e.to_string());
                        }
                        if ui
                            .add_enabled(plan.is_ok(), egui::Button::new("Create PLC cabinet"))
                            .clicked()
                        {
                            *ask = Some(Ask::Create);
                        }
                        ui.weak("A new project: supply pages, channel pages, field devices, terminals and a sized cabinet.");
                    },
                );
                    });
            },
        );
    });
}

/// The check step: what the plan or the project's PLC checks say.
fn check_step(ui: &mut egui::Ui, design: &Design, have: Option<&Have>) {
    let p = Palette::of(ui);
    if let Some(have) = have {
        ui.strong("This project");
        if have.issues.is_empty() {
            ui.colored_label(p.success, "No PLC problems found.");
        }
        for (red, text) in &have.issues {
            ui.colored_label(if *red { p.error } else { p.warning }, text);
        }
        ui.add_space(space::M);
    }
    ui.strong("The design on the Design step");
    match design.station().plan() {
        Ok(plan) => {
            ui.colored_label(p.success, "It can be built.");
            for note in &plan.notes {
                ui.label(note);
            }
        }
        Err(e) => {
            ui.colored_label(p.warning, e.to_string());
        }
    }
}

/// The deliver step: the project's documents and what to do next.
fn deliver_step(ui: &mut egui::Ui, have: Option<&Have>, ask: &mut Option<Ask>) {
    let Some(have) = have else {
        ui.label("The project has no PLC cards yet. Make a cabinet on the Design step, or open a project with cards.");
        return;
    };
    ui.label(format!(
        "{} cards, {} channels, {} wired signals, {} spare{}",
        have.cards,
        have.channels,
        have.signals,
        have.spare,
        if have.safety > 0 {
            format!(", {} safety cards", have.safety)
        } else {
            String::new()
        }
    ));
    let groups: [(&str, &[(&str, Ask)]); 3] = [
        (
            "Documents",
            &[
                ("I/O list", Ask::Report("io")),
                ("Terminals", Ask::Report("terminals")),
                ("Wire list", Ask::Report("wires")),
                ("Bill of materials", Ask::Report("bom")),
                ("I/O check workbook (Excel)", Ask::Workbook),
            ],
        ),
        (
            "Hardware",
            &[("Cards and addresses", Ask::Command("plc.overview"))],
        ),
        (
            "Program and test",
            &[
                ("Open the virtual PLC", Ask::Command("sim.plc_program")),
                ("Training plants", Ask::Command("sim.training_plant")),
            ],
        ),
    ];
    for (title, buttons) in groups {
        ui.add_space(space::M);
        ui.strong(title);
        ui.horizontal_wrapped(|ui| {
            for (label, action) in buttons {
                if ui.button(*label).clicked() {
                    *ask = Some(match action {
                        Ask::Report(id) => Ask::Report(id),
                        Ask::Command(id) => Ask::Command(id),
                        Ask::Create => Ask::Create,
                        Ask::Workbook => Ask::Workbook,
                        Ask::Preset(name) => Ask::Preset(name),
                    });
                }
            }
        });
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
        let mut issues: Vec<(bool, String)> = index
            .issues()
            .iter()
            .map(|i| (i.is_error(), i.message(project)))
            .collect();
        issues.sort_by_key(|i| !i.0);
        Some(Have {
            cards: cards.len(),
            channels: rows.len(),
            spare,
            signals: rows.len() - spare,
            safety: cards.iter().filter(|c| c.safe).count(),
            issues,
        })
    }

    /// Opens the workbench where it fits the open project.
    pub(in crate::app) fn open_plc_workbench(&mut self) {
        let has_cards = self
            .backend
            .document()
            .is_some_and(|d| !novo_plc::cards(d.project()).is_empty());
        self.wb.plc.workbench.open_for(has_cards);
    }

    pub(in crate::app) fn plc_workbench_window(&mut self, ctx: &egui::Context) {
        if !self.wb.plc.workbench.open {
            return;
        }
        let have = self.plc_have();
        let mut open = true;
        let mut ask = None;
        let mut edit: Option<Edit> = None;
        let mut rack_state = std::mem::take(&mut self.wb.plc.workbench.rack);
        let mut view = self.wb.plc.workbench.view;
        let mut step = self.wb.plc.workbench.step;
        let mut picked = self.wb.plc.workbench.picked;
        let mut design = self
            .wb
            .plc
            .workbench
            .design
            .take()
            .unwrap_or_else(|| Design::preset(PRESETS[0].0));
        let screen = ctx.content_rect();
        let width = if screen.width() > 1500.0 {
            1200.0
        } else {
            1040.0
        };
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
                    "Start from a preset, change the signals and watch the preview. A new design makes \
nothing until Create; This project's rack changes the project at once. Check lists problems, Deliver opens the documents and the next steps.",
                );
                let problems = have.as_ref().map(|h| h.issues.len());
                kit::step_bar(ui, &SUITE_STEPS, &mut step, &[None, None, problems]);
                ui.separator();
                ui.set_min_height((screen.height() - 220.0).max(300.0));
                match step {
                    0 => {
                        egui::ScrollArea::vertical()
                            .id_salt("plc_workbench_start")
                            .show(ui, |ui| start(ui, &mut picked, &mut ask));
                    }
                    1 => {
                        if have.is_some() {
                            segmented(ui, &mut view, &["This project's rack", "New design"]);
                            ui.add_space(space::M);
                        }
                        if have.is_some() && view == 0 {
                            egui::ScrollArea::vertical()
                                .id_salt("plc_workbench_rack")
                                .auto_shrink([false, false])
                                .show(ui, |ui| edit = self.plc_rack_ui(ui, &mut rack_state));
                        } else {
                            design_step(ui, &mut design, &mut ask);
                        }
                    }
                    2 => check_step(ui, &design, have.as_ref()),
                    _ => deliver_step(ui, have.as_ref(), &mut ask),
                }
            });
        let bench = &mut self.wb.plc.workbench;
        (bench.step, bench.picked, bench.view) = (step, picked, view);
        bench.design = Some(design);
        if !open {
            bench.open = false;
        }
        if let Some(edit) = edit {
            // What opens its own window or shows the drawing needs the workbench out of the way.
            if matches!(edit, Edit::AddCard | Edit::Renumber | Edit::Show(_)) {
                self.wb.plc.workbench.open = false;
            }
            self.plc_rack_edit(edit, &mut rack_state);
        }
        self.wb.plc.workbench.rack = rack_state;
        match ask {
            Some(Ask::Preset(name)) => {
                self.wb.plc.workbench.design = Some(Design::preset(name));
                self.wb.plc.workbench.step = 1;
                self.wb.plc.workbench.view = 1;
            }
            Some(Ask::Create) => {
                if let Some(design) = &self.wb.plc.workbench.design {
                    let station = design.station();
                    self.wb.plc.workbench.open = false;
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
            Some(Ask::Workbook) => self.write_plc_handover(),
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
