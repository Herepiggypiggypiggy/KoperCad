//! "Electrical inputs" (Check menu, `check.electrical_inputs`): the project
//! numbers the standards rules and the calculations read. Without a supply
//! short-circuit current (or a transformer), a voltage-drop limit, the
//! panel's SCCR and the machine data, those rules stay "unknown" and the
//! calculations stay silent; this window is where they are entered. Every
//! entry is one undo step and is written with
//! [`novo_checks::standards::set_info_property`] under the key the checks
//! read.

use std::collections::HashMap;

use eframe::egui;
use novo_checks::calc_view::inputs as calc;
use novo_checks::standards::{self, keys};
use novo_core::{Project, Value};
use novo_theme::widgets;

use super::{Level, NovoApp};

/// One number the project states.
#[derive(Debug, Clone, Copy)]
pub(super) struct Field {
    pub key: &'static str,
    pub label: &'static str,
    pub unit: &'static str,
    pub hint: &'static str,
    /// Whole numbers only (phases).
    pub integer: bool,
    /// Smallest accepted value (a diversity factor is at least 0.1).
    pub min: f64,
    /// Largest accepted value (a diversity factor is at most 1).
    pub max: f64,
}

const fn field(
    key: &'static str,
    label: &'static str,
    unit: &'static str,
    hint: &'static str,
) -> Field {
    Field {
        key,
        label,
        unit,
        hint,
        integer: false,
        min: 0.0,
        max: f64::INFINITY,
    }
}

/// The supply: either a stated fault current or a transformer.
pub(super) const SUPPLY: [Field; 10] = [
    field(calc::SUPPLY_VOLTAGE_V, "System voltage", "V", "400"),
    field(
        calc::SUPPLY_SHORT_CIRCUIT_KA,
        "Short-circuit current Ik (max)",
        "kA",
        "10",
    ),
    field(
        calc::SUPPLY_MIN_SHORT_CIRCUIT_KA,
        "Short-circuit current Ik (min)",
        "kA",
        "4",
    ),
    field(calc::SUPPLY_TRANSFORMER_KVA, "Transformer", "kVA", "630"),
    field(calc::SUPPLY_UK_PERCENT, "Transformer uk", "%", "4"),
    field(
        calc::SUPPLY_TRANSFORMER_PK_W,
        "Transformer load losses",
        "W",
        "6500",
    ),
    field(
        calc::SUPPLY_NETWORK_SK_MVA_MAX,
        "Network behind it, Sk (max)",
        "MVA",
        "500",
    ),
    field(
        calc::SUPPLY_NETWORK_SK_MVA_MIN,
        "Network behind it, Sk (min)",
        "MVA",
        "250",
    ),
    field(
        calc::SUPPLY_GENERATOR_KVA,
        "Standby generator",
        "kVA",
        "none",
    ),
    field(
        calc::SUPPLY_GENERATOR_SUSTAINED_RATIO,
        "Generator sustained Ik",
        "x rated",
        "3",
    ),
];

pub(super) const LIMITS: [Field; 3] = [
    field(calc::VOLTAGE_DROP_PCT, "Voltage-drop limit", "%", "5"),
    field(keys::PANEL_SCCR_KA, "Panel SCCR (marked)", "kA", "10"),
    field(
        crate::app::heat::wires::WIRE_CURRENT_FACTOR,
        "Wire heat: share of load current (0 to 1)",
        "",
        "e.g. 0.8",
    ),
];

/// How the single-line diagram sums the currents at the supply; a factor on
/// one device is a property of that device (`diversity_factor`).
pub(super) const DISTRIBUTION: [Field; 1] = [Field {
    key: novo_checks::single_line::SUPPLY_DIVERSITY_FACTOR,
    label: "Diversity factor at the supply",
    unit: "(0.1 to 1, e.g. 0.8)",
    hint: "none",
    integer: false,
    min: 0.1,
    max: 1.0,
}];

pub(super) const MACHINE: [Field; 4] = [
    field(keys::RATED_VOLTAGE_V, "Rated supply voltage", "V", "400"),
    Field {
        key: keys::PHASES,
        label: "Phases",
        unit: "",
        hint: "3",
        integer: true,
        min: 0.0,
        max: f64::INFINITY,
    },
    field(keys::FREQUENCY_HZ, "Frequency", "Hz", "50"),
    field(
        keys::FULL_LOAD_CURRENT_A,
        "Full-load current of the machine",
        "A",
        "63",
    ),
];

/// A number as text for an entry box.
fn shown_text(project: &Project, key: &str) -> String {
    match project.info().properties.get(key) {
        Some(Value::Float(f)) => format!("{f}"),
        Some(Value::Int(i)) => i.to_string(),
        Some(Value::Text(t)) => t.clone(),
        _ => String::new(),
    }
}

/// Reads an entry: empty clears the property, a positive number sets it.
pub(super) fn parse_input(field: &Field, text: &str) -> Result<Option<Value>, String> {
    let text = text.trim().replace(',', ".");
    if text.is_empty() {
        return Ok(None);
    }
    let v: f64 = text
        .parse()
        .ok()
        .filter(|v: &f64| v.is_finite() && *v > 0.0 && *v >= field.min && *v <= field.max)
        .ok_or_else(|| {
            if field.max.is_finite() {
                format!(
                    "\"{text}\" is not a number from {} to {} for {}",
                    if field.min > 0.0 {
                        format!("{}", field.min)
                    } else {
                        "above 0".to_string()
                    },
                    field.max,
                    field.label
                )
            } else {
                format!("\"{text}\" is not a positive number for {}", field.label)
            }
        })?;
    if field.integer {
        if v.fract() != 0.0 {
            return Err(format!("{} is a whole number", field.label));
        }
        return Ok(Some(Value::Int(v as i64)));
    }
    Ok(Some(Value::Float(v)))
}

/// Three-way answer for a yes/no that may be unstated.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stated {
    Unknown,
    Yes,
    No,
}

fn estop_of(project: &Project) -> Stated {
    stated_of(project, keys::ESTOP_REQUIRED)
}

fn stated_of(project: &Project, key: &str) -> Stated {
    match project.info().properties.get(key) {
        Some(Value::Bool(true)) => Stated::Yes,
        Some(Value::Bool(false)) => Stated::No,
        _ => Stated::Unknown,
    }
}

fn stated_value(s: Stated) -> Option<Value> {
    match s {
        Stated::Unknown => None,
        Stated::Yes => Some(Value::Bool(true)),
        Stated::No => Some(Value::Bool(false)),
    }
}

/// Project inputs of IEC 60204-1 (7.8, 7.7, 9.4.3.1) that are a statement,
/// not a number.
const PHASE_RISK: &str = "machine.phase_sequence_risk";
const EARTH_FAULT: &str = "machine.earth_fault_protection";
const INSULATION_METHOD: &str = "machine.control_insulation_method";

/// The control circuit method of 9.4.3.1, as the project states it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Method {
    Unknown,
    A,
    B,
    C,
    D,
}

fn method_of(project: &Project) -> Method {
    match project.info().properties.get(INSULATION_METHOD) {
        Some(Value::Text(t)) => match t.trim().to_ascii_lowercase().as_str() {
            "a" => Method::A,
            "b" => Method::B,
            "c" => Method::C,
            "d" => Method::D,
            _ => Method::Unknown,
        },
        _ => Method::Unknown,
    }
}

/// The window's entry boxes while they are edited.
#[derive(Debug, Default)]
pub(super) struct ElectricalWindow {
    buffers: HashMap<&'static str, String>,
    plant_buffers: HashMap<&'static str, String>,
    /// A drop-down a lesson step points at: the window scrolls it into view once.
    pub(in crate::app) reveal: Option<&'static str>,
}

impl NovoApp {
    pub(super) fn toggle_electrical(&mut self) {
        if self.wb.engineering.electrical.take().is_none() && self.is_open() {
            // The earth-fault lesson sends the learner to a row below the fold (R2B48-6).
            let reveal = self
                .learn_step_is("alu-323-earth-fault", "method")
                .then_some("electrical.control_method");
            self.wb.engineering.electrical = Some(ElectricalWindow {
                reveal,
                ..ElectricalWindow::default()
            });
        }
    }

    pub(super) fn electrical_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.electrical.take() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project().clone()) else {
            return;
        };
        let mut commits: Vec<(Field, String)> = Vec::new();
        let mut text_commits: Vec<super::electrical_plant::TextCommit> = Vec::new();
        let mut anchors: Vec<super::electrical_plant::Anchored> = Vec::new();
        let mut estop = estop_of(&project);
        let estop_before = estop;
        let mut phase_risk = stated_of(&project, PHASE_RISK);
        let phase_risk_before = phase_risk;
        let mut earth_fault = stated_of(&project, EARTH_FAULT);
        let earth_fault_before = earth_fault;
        let mut method = method_of(&project);
        let method_before = method;
        let mut open = true;
        let mut to_calc = false;
        super::panel::dialog(ctx, "Electrical inputs", [560.0, 560.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(ui.ctx(),
                    "The numbers the standards rules and the calculations read. A blank box is \
unknown and is never guessed; results that need it say so.",
                );
                super::dialog_ui::explained(ui, "Blank means unknown, never guessed", "The numbers the standards rules and the calculations read. A blank box is unknown: the rule says so and the calculation stays silent, nothing is guessed.");
                ui.add_space(4.0);
                let supplied = project
                    .info()
                    .properties
                    .contains_key(calc::SUPPLY_SHORT_CIRCUIT_KA)
                    || (project.info().properties.contains_key(calc::SUPPLY_TRANSFORMER_KVA)
                        && project.info().properties.contains_key(calc::SUPPLY_UK_PERCENT));
                if !supplied {
                    ui.colored_label(
                        crate::theme::ui_palette().warning,
                        "No supply stated: enter Ik, or a transformer with its uk. Breaking-capacity, disconnection and short-circuit results need it.",
                    );
                }
                widgets::section_label(ui, "Supply");
                grid(ui, "electrical_supply", &SUPPLY, &project, &mut win, &mut commits);
                ui.weak("A transformer (kVA and uk) replaces the Ik value; the network's Sk is optional.");
                super::electrical_plant::plant_section(
                    ui,
                    &project,
                    &mut win.plant_buffers,
                    &mut super::electrical_plant::Out {
                        commits: &mut text_commits,
                        anchors: &mut anchors,
                        reveal: &mut win.reveal,
                    },
                );
                super::dialog_ui::explained(ui, "Networks and distance", "One network per line: name; volts; hertz or DC; phases. Name each voltage network (3.3 kV, 1 kV drive side, 440 V 60 Hz, 12 V DC) on its own line. A device says which one it is on, and how far it sits from its supply, under Calculation inputs in the Inspector. Drop figures are a model: copper at working temperature, planning reactance, nominal voltage.");
                widgets::section_label(ui, "Limits");
                grid(ui, "electrical_limits", &LIMITS, &project, &mut win, &mut commits);
                widgets::section_label(ui, "Distribution");
                grid(ui, "electrical_distribution", &DISTRIBUTION, &project, &mut win, &mut commits);
                super::dialog_ui::explained(ui, "Diversity factor", "Used by the single-line diagram: the sum of the branch currents at the supply times this factor. Blank means no diversity. A device can state its own in its property diversity_factor.");
                widgets::section_label(ui, "Machine");
                grid(ui, "electrical_machine", &MACHINE, &project, &mut win, &mut commits);
                ui.horizontal_wrapped(|ui| {
                    ui.label("Emergency stop required");
                    let choices = [
                        (Stated::Unknown, "not stated"),
                        (Stated::Yes, "yes"),
                        (Stated::No, "no (risk assessment says so)"),
                    ];
                    novo_theme::kit::dropdown_of_sized(ui, "electrical_estop", &mut estop, &choices, 220.0);
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Wrong phase sequence is a risk");
                    let choices = [
                        (Stated::Unknown, "not stated"),
                        (Stated::Yes, "yes"),
                        (Stated::No, "no (risk assessment says so)"),
                    ];
                    novo_theme::kit::dropdown_of_sized(ui, "electrical_phase_risk", &mut phase_risk, &choices, 220.0);
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Earth-fault protection wanted");
                    let choices = [
                        (Stated::Unknown, "not stated"),
                        (Stated::Yes, "yes"),
                        (Stated::No, "no"),
                    ];
                    novo_theme::kit::dropdown_of_sized(ui, "electrical_earth_fault", &mut earth_fault, &choices, 220.0);
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Control circuit insulation fault method");
                    let choices = [
                        (Method::Unknown, "not stated"),
                        (Method::A, "a) earthed, transformer"),
                        (Method::B, "b) unearthed, insulation monitor"),
                        (Method::C, "c) earthed centre tap"),
                        (Method::D, "d) no transformer"),
                    ];
                    // The same list as `dropdown_of_sized`, keeping its response for the anchor.
                    let labels: Vec<&str> = choices.iter().map(|c| c.1).collect();
                    let mut index = choices.iter().position(|c| c.0 == method).unwrap_or(0);
                    let (response, changed) = novo_theme::kit::dropdown_sized(ui, "electrical_insulation_method", &mut index, &labels, 220.0);
                    if changed && let Some(c) = choices.get(index) {
                        method = c.0;
                    }
                    // A lesson step that reads this row gets it scrolled into view (R2B48-6).
                    if win.reveal == Some("electrical.control_method") {
                        super::electrical_plant::scroll_to_row(ui, &response);
                        win.reveal = None;
                    }
                    anchors.push(("electrical.control_method", response.rect, "Control circuit insulation fault method"));
                });
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Open the calculations").clicked() {
                        to_calc = true;
                    }
                    ui.weak("Installation method and ambient temperature are in Standards check.");
                });
            });
        for (id, rect, label) in anchors {
            self.anchor(id, rect, label);
        }
        for (field, text) in commits {
            self.apply_electrical_input(&field, &text);
        }
        for (key, label, value) in text_commits {
            self.edit_project(&format!("Set {label}"), |tx| {
                standards::set_info_property(tx, key, value)
            });
        }
        if estop != estop_before {
            let value = match estop {
                Stated::Unknown => None,
                Stated::Yes => Some(Value::Bool(true)),
                Stated::No => Some(Value::Bool(false)),
            };
            self.edit_project("Emergency stop requirement", |tx| {
                standards::set_info_property(tx, keys::ESTOP_REQUIRED, value)
            });
        }
        if phase_risk != phase_risk_before {
            self.edit_project("Phase sequence risk", |tx| {
                standards::set_info_property(tx, PHASE_RISK, stated_value(phase_risk))
            });
        }
        if earth_fault != earth_fault_before {
            self.edit_project("Earth-fault protection wanted", |tx| {
                standards::set_info_property(tx, EARTH_FAULT, stated_value(earth_fault))
            });
        }
        if method != method_before {
            let value = match method {
                Method::Unknown => None,
                Method::A => Some(Value::Text("a".into())),
                Method::B => Some(Value::Text("b".into())),
                Method::C => Some(Value::Text("c".into())),
                Method::D => Some(Value::Text("d".into())),
            };
            self.edit_project("Control circuit insulation method", |tx| {
                standards::set_info_property(tx, INSULATION_METHOD, value)
            });
        }
        if to_calc {
            self.learn_command("check.calculations");
            self.toggle_calculations();
        }
        if open {
            self.wb.engineering.electrical = Some(win);
        }
    }

    /// Writes one entry as one undo step; a refused entry is shown.
    pub(super) fn apply_electrical_input(&mut self, field: &Field, text: &str) -> bool {
        match parse_input(field, text) {
            Ok(value) => {
                // An earlier refusal of this box no longer applies.
                self.dismiss_toasts();
                self.edit_project(&format!("Set {}", field.label), |tx| {
                    standards::set_info_property(tx, field.key, value)
                })
            }
            Err(why) => {
                self.message(Level::Warning, why);
                false
            }
        }
    }
}

/// A labelled grid of entry boxes. A box is committed when it loses focus
/// with changed text; while it has focus it keeps what is typed.
fn grid(
    ui: &mut egui::Ui,
    id: &str,
    fields: &[Field],
    project: &Project,
    win: &mut ElectricalWindow,
    commits: &mut Vec<(Field, String)>,
) {
    egui::Grid::new(id).num_columns(3).show(ui, |ui| {
        for f in fields {
            let shown = shown_text(project, f.key);
            let edit_id = egui::Id::new(("electrical_input", f.key));
            let typing = crate::app::inspector::still_typing(ui.ctx(), edit_id);
            let buffer = win.buffers.entry(f.key).or_default();
            if !typing {
                buffer.clone_from(&shown);
            }
            ui.label(f.label);
            let response = ui
                .add(
                    egui::TextEdit::singleline(buffer)
                        .id(edit_id)
                        .hint_text(f.hint)
                        .desired_width(90.0),
                )
                .on_hover_text(f.label);
            ui.weak(f.unit);
            if response.lost_focus() && buffer.trim() != shown.trim() {
                commits.push((*f, buffer.clone()));
            }
            ui.end_row();
        }
    });
}
