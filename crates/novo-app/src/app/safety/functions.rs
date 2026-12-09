//! The "Project safety functions" part of the Safety window (`check.safety`,
//! Check > Safety functions): sensor, logic and actuator blocks whose parts
//! are bound to devices of the project by tag. B10d or MTTFd is typed in or
//! taken from the bound device (properties `b10d_cycles`, `mttfd_years`).
//! The achieved PL against the required one is shown here and raised as
//! Problems in the Issues list when it falls short.
//!
//! Calculation aid, not a certification: see the disclaimer in the window.

use eframe::egui;
use novo_checks::safety::{
    B10D_CYCLES, Basis, Block, FUNCTIONS_KEY, MTTFD_YEARS, PartRef, Rating, Role, SafetyFunction,
    encode, functions, rate,
};
use novo_checks::safety_spec::{self, MODES, Spec, Weight};
use novo_core::Project;
use novo_theme::widgets;

use crate::app::NovoApp;

/// The working copy of the stored functions.
#[derive(Debug, Default)]
pub(in crate::app) struct BoundFunctions {
    pub list: Vec<SafetyFunction>,
    pub selected: usize,
    /// Edited and not yet written to the project.
    pub dirty: bool,
}

impl BoundFunctions {
    /// Takes the stored functions again when nothing is being edited, so
    /// undo and redo show up in the window.
    pub(in crate::app) fn sync(&mut self, project: &Project) {
        if !self.dirty {
            let stored = functions(project);
            if stored != self.list {
                self.list = stored;
            }
        }
        if self.selected >= self.list.len() {
            self.selected = self.list.len().saturating_sub(1);
        }
    }
}

/// Text of one rating for "Copy as text".
pub(in crate::app) fn rating_text(rating: &Rating) -> String {
    use std::fmt::Write as _;
    let mut out = format!(
        "Safety function \"{}\": required {}\n",
        rating.name,
        if rating.sil_route {
            rating.required_sil.to_string()
        } else {
            rating.required.to_string()
        }
    );
    if rating.sil_route {
        out.push_str("  Route: IEC 62061 (estimate)\n");
    }
    for why in &rating.stop {
        let _ = writeln!(out, "  Stop: {why}");
    }
    for (b, sil) in rating.blocks.iter().zip(&rating.sil_blocks) {
        if rating.sil_route {
            match sil {
                Some(r) => {
                    let _ = writeln!(
                        out,
                        "  {} {}: PFH {:.2e} /h, {} (SFF {:.0} %, HFT {})",
                        b.role.label(),
                        b.name,
                        r.pfh,
                        r.sil,
                        r.sff_percent,
                        r.hft
                    );
                }
                None => {
                    let _ = writeln!(out, "  {} {}: not rated", b.role.label(), b.name);
                }
            }
            for text in &b.binding {
                let _ = writeln!(out, "    {text}");
            }
            continue;
        }
        match &b.result {
            Some(r) => {
                let _ = writeln!(
                    out,
                    "  {} {}: PFHd {:.2e} /h, {}",
                    b.role.label(),
                    b.name,
                    r.pfhd,
                    r.pl
                );
            }
            None => {
                let _ = writeln!(out, "  {} {}: not rated", b.role.label(), b.name);
            }
        }
        for text in &b.binding {
            let _ = writeln!(out, "    {text}");
        }
    }
    if let Some(t) = rating.sil_total.as_ref().filter(|_| rating.sil_route) {
        let _ = writeln!(
            out,
            "  Total PFH {:.2e} /h, achieved {}: {}",
            t.pfh,
            t.sil,
            if rating.met() == Some(true) {
                "met"
            } else {
                "NOT met"
            }
        );
        let _ = writeln!(out, "{}", novo_safety::SIL_DISCLAIMER);
        return out;
    }
    match &rating.total {
        Some(t) => {
            let _ = writeln!(
                out,
                "  Total PFHd {:.2e} /h, achieved {}: {}",
                t.pfhd,
                t.pl,
                if rating.met() == Some(true) {
                    "met"
                } else {
                    "NOT met"
                }
            );
        }
        None => {
            let _ = writeln!(out, "  Not rated until every part has data and a device");
        }
    }
    let _ = writeln!(out, "{}", novo_safety::DISCLAIMER);
    out
}

/// The specification of a function as text, with what disagrees with the design.
pub(in crate::app) fn spec_text(project: &Project, f: &SafetyFunction, rating: &Rating) -> String {
    use std::fmt::Write as _;
    let Some(spec) = f.spec.as_ref() else {
        return String::new();
    };
    let mut out = String::from("  Specification:\n");
    for (k, v) in safety_spec::lines(spec) {
        let _ = writeln!(out, "    {k}: {v}");
    }
    for item in safety_spec::findings(project, f, rating).unwrap_or_default() {
        let _ = writeln!(out, "    Differs: {}", item.text);
    }
    out
}

/// Draws the section. `copy` receives the text for the clipboard.
pub(in crate::app) fn section(
    ui: &mut egui::Ui,
    project: &Project,
    state: &mut BoundFunctions,
    copy: &mut Option<String>,
    export: &mut Option<bool>,
) {
    widgets::section_label(ui, "Project safety functions");
    crate::app::dialog_ui::hint(
        ui,
        &format!(
            "Bound to devices by tag; stored in the project ({FUNCTIONS_KEY}) and listed in Issues when the level is not met. Set {B10D_CYCLES} or {MTTFD_YEARS} on a device or its part to take the number from there."
        ),
    );
    if novo_checks::safety::unreadable(project) && !state.dirty {
        ui.colored_label(
            crate::theme::ui_palette().error,
            "The stored safety functions cannot be read. Editing here replaces them.",
        );
    }
    // Wrapped: with a few dozen functions the row would run off the window.
    ui.horizontal_wrapped(|ui| {
        for (i, f) in state.list.iter().enumerate() {
            if ui.selectable_label(state.selected == i, &f.name).clicked() {
                state.selected = i;
            }
        }
        if ui.button("New safety function").clicked() {
            let n = state.list.len() + 1;
            state
                .list
                .push(SafetyFunction::new(format!("Safety function {n}")));
            state.selected = state.list.len() - 1;
            state.dirty = true;
        }
    });
    let devices: Vec<String> = {
        let mut v: Vec<String> = project.devices().map(|d| d.tag.to_string()).collect();
        v.sort();
        v.dedup();
        v
    };
    let Some(f) = state.list.get_mut(state.selected) else {
        crate::app::dialog_ui::hint(ui, "No safety function yet.");
        return;
    };
    let rating = rate(project, f);
    let mut changed = false;
    let mut remove = false;
    ui.horizontal(|ui| {
        ui.label("Name");
        changed |= ui
            .add(egui::TextEdit::singleline(&mut f.name).desired_width(200.0))
            .changed();
        if ui.button("Delete function").clicked() {
            remove = true;
        }
    });
    ui.horizontal(|ui| {
        changed |= choice(ui, "Severity", &mut f.severity, &["S1", "S2"]);
        changed |= choice(ui, "Exposure", &mut f.frequency, &["F1", "F2"]);
        changed |= choice(ui, "Avoidance", &mut f.avoidance, &["P1", "P2"]);
    });
    ui.horizontal(|ui| {
        let mut route = usize::from(f.sil_route());
        ui.label("Route");
        if widgets::segmented(ui, &mut route, &["ISO 13849-1", "IEC 62061"]) {
            f.route = if route == 1 { "sil" } else { "pl" }.to_owned();
            changed = true;
        }
        if f.sil_route() {
            // "from PL" follows the risk graph; 0 to 3 is typed by the user.
            let mut at = f.required_sil.map_or(0, |n| usize::from(n) + 1);
            if novo_theme::kit::dropdown_sized(
                ui,
                ("safety_req_sil", 0, 0, "sil"),
                &mut at,
                &[
                    "Required SIL from risk graph",
                    "SIL 0",
                    "SIL 1",
                    "SIL 2",
                    "SIL 3",
                ],
                190.0,
            )
            .1
            {
                f.required_sil = at.checked_sub(1).map(|n| n as u8);
                changed = true;
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label("Stop function");
        let mut kind = match f.kind.as_str() {
            "estop" => 0,
            "protective" => 1,
            _ => 2,
        };
        if widgets::segmented(
            ui,
            &mut kind,
            &["Emergency stop", "Protective stop", "Other"],
        ) {
            f.kind = ["estop", "protective", "other"][kind].to_owned();
            changed = true;
        }
        let mut at = f.stop_category.map_or(0, |n| usize::from(n) + 1);
        if novo_theme::kit::dropdown_sized(
            ui,
            ("safety_stop_cat", 0, 0, "cat"),
            &mut at,
            &[
                "Stop category not stated",
                "Stop category 0",
                "Stop category 1",
                "Stop category 2",
            ],
            170.0,
        )
        .1
        {
            f.stop_category = at.checked_sub(1).map(|n| n as u8);
            changed = true;
        }
    });
    if f.kind != "other" || f.stop_category.is_some() {
        ui.horizontal(|ui| {
            if f.stop_category == Some(1) {
                ui.label("Stop delay s");
                let mut d = f.stop_delay_s.unwrap_or(0.0);
                if ui
                    .add(
                        novo_theme::kit::NumberField::new(&mut d)
                            .range(0.0..=3600.0)
                            .decimals(4),
                    )
                    .changed()
                {
                    f.stop_delay_s = (d > 0.0).then_some(d);
                    changed = true;
                }
            }
            changed |= choice(ui, "Reset", &mut f.reset, &["manual", "auto"]);
            changed |= ui.checkbox(&mut f.latching, "Latching").changed();
            changed |= ui
                .checkbox(&mut f.restart_on_reset, "Restarts on reset")
                .changed();
        });
    }
    changed |= spec_section(ui, f, &rating, project);
    ui.horizontal(|ui| {
        ui.label("Days per year");
        changed |= ui
            .add(
                novo_theme::kit::NumberField::new(&mut f.days)
                    .range(1.0..=366.0)
                    .decimals(4),
            )
            .changed();
        ui.label("Hours per day");
        changed |= ui
            .add(
                novo_theme::kit::NumberField::new(&mut f.hours)
                    .range(0.1..=24.0)
                    .decimals(4),
            )
            .changed();
        ui.label("Cycle s");
        changed |= ui
            .add(
                novo_theme::kit::NumberField::new(&mut f.cycle_s)
                    .range(0.1..=86_400.0)
                    .decimals(4),
            )
            .changed();
    });
    for (i, block) in f.blocks.iter_mut().enumerate() {
        let shown = rating.blocks.get(i);
        let title = format!(
            "{} · {} · {}",
            block.role.label(),
            block.name,
            if rating.sil_route {
                rating
                    .sil_blocks
                    .get(i)
                    .and_then(|b| b.as_ref())
                    .map_or("not rated".to_owned(), |r| r.sil.to_string())
            } else {
                shown
                    .and_then(|b| b.result.as_ref())
                    .map_or("not rated".to_owned(), |r| r.pl.to_string())
            }
        );
        egui::CollapsingHeader::new(title)
            .id_salt(("safety_block", i))
            .default_open(true)
            .show(ui, |ui| {
                changed |= block_ui(ui, i, block, &devices);
                if let Some(b) = shown {
                    for text in &b.binding {
                        ui.colored_label(crate::theme::ui_palette().warning, text);
                    }
                }
            });
    }
    ui.horizontal(|ui| {
        for role in [Role::Sensor, Role::Logic, Role::Actuator] {
            if ui
                .button(format!("Add {}", role.label().to_lowercase()))
                .clicked()
            {
                f.blocks.push(Block::new(role, role.label()));
                changed = true;
            }
        }
    });
    let warn = crate::theme::ui_palette().warning;
    for why in &rating.stop {
        ui.colored_label(warn, why);
    }
    let (required, rated) = if rating.sil_route {
        (
            if rating.required_sil == novo_safety::Sil::None {
                "none".to_owned()
            } else {
                rating.required_sil.to_string()
            },
            rating.sil_total.as_ref().map(|t| {
                let level = if t.sil == novo_safety::Sil::None {
                    "no SIL claimed".to_owned()
                } else {
                    t.sil.to_string()
                };
                format!("{level} (PFH {:.2e} /h)", t.pfh)
            }),
        )
    } else {
        (
            rating.required.to_string(),
            rating
                .total
                .as_ref()
                .map(|t| format!("{} (PFHd {:.2e} /h)", t.pl, t.pfhd)),
        )
    };
    match rated {
        Some(text) => {
            let ok = rating.met() == Some(true);
            crate::app::model_labels::badge(ui, crate::app::model_labels::Model::Pfhd);
            ui.colored_label(
                if ok {
                    crate::theme::ui_palette().success
                } else {
                    crate::theme::ui_palette().error
                },
                format!(
                    "Achieved {text} against required {required}: {}",
                    if ok { "met" } else { "NOT met" }
                ),
            );
        }
        None => {
            ui.colored_label(
                warn,
                format!("Required {required}. Not rated until every part has a device and data."),
            );
        }
    }
    if rating.sil_route {
        crate::app::dialog_ui::explained(
            ui,
            "Model, not a measurement",
            novo_safety::SIL_DISCLAIMER,
        );
    } else {
        crate::app::model_labels::note(ui, crate::app::model_labels::Model::Pfhd);
    }
    ui.horizontal(|ui| {
        if ui.button("Copy function as text").clicked() {
            *copy = Some(format!(
                "{}{}",
                rating_text(&rating),
                spec_text(project, f, &rating)
            ));
        }
        if ui
            .button("Export summary (PDF)")
            .on_hover_text("Writes <project> safety.pdf next to the project file")
            .clicked()
        {
            *export = Some(false);
        }
        if ui
            .button("Export one sheet per function (PDF)")
            .on_hover_text(
                "One page per safety function for the technical file: <project> safety sheets.pdf next to the project file. A model estimate, not a certification",
            )
            .clicked()
        {
            *export = Some(true);
        }
    });
    if remove {
        let at = state.selected;
        state.list.remove(at);
        changed = true;
    }
    state.dirty |= changed;
}

/// A choice among a few short values, as a segmented control.
fn choice(ui: &mut egui::Ui, label: &str, value: &mut String, options: &[&str]) -> bool {
    if !label.is_empty() {
        ui.label(label);
    }
    let mut index = options.iter().position(|o| value == o).unwrap_or(0);
    if widgets::segmented(ui, &mut index, options) {
        *value = options[index].to_owned();
        return true;
    }
    false
}

fn block_ui(ui: &mut egui::Ui, index: usize, block: &mut Block, devices: &[String]) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label("Name");
        changed |= ui
            .add(egui::TextEdit::singleline(&mut block.name).desired_width(160.0))
            .changed();
        ui.label("Category");
        changed |= choice(ui, "", &mut block.category, &["B", "1", "2", "3", "4"]);
    });
    ui.horizontal(|ui| {
        ui.label("DCavg %");
        changed |= ui
            .add(
                novo_theme::kit::NumberField::new(&mut block.dc_percent)
                    .range(0.0..=99.9)
                    .decimals(4),
            )
            .changed();
        ui.label("CCF score");
        changed |= novo_theme::kit::integer_field(ui, &mut block.ccf, "", 0..=100).changed();
    });
    ui.label("Channel 1");
    changed |= parts_ui(ui, ("c1", index), &mut block.channel1, devices);
    ui.label("Channel 2 (blank: same as channel 1)");
    changed |= parts_ui(ui, ("c2", index), &mut block.channel2, devices);
    changed
}

fn parts_ui(
    ui: &mut egui::Ui,
    id: (&str, usize),
    list: &mut Vec<PartRef>,
    devices: &[String],
) -> bool {
    let mut changed = false;
    let mut remove = None;
    for (i, p) in list.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            changed |= ui
                .add(egui::TextEdit::singleline(&mut p.name).desired_width(110.0))
                .changed();
            let bound = p.device.clone().unwrap_or_default();
            let mut names: Vec<&str> = vec!["no device"];
            names.extend(devices.iter().map(String::as_str));
            let mut at = devices
                .iter()
                .position(|d| *d == bound)
                .map_or(0, |n| n + 1);
            if !bound.is_empty() && at == 0 {
                names.push(bound.as_str());
                at = names.len() - 1;
            }
            if novo_theme::kit::dropdown_sized(
                ui,
                (id.0, id.1, i, "device"),
                &mut at,
                &names,
                110.0,
            )
            .1
            {
                p.device = at.checked_sub(1).and_then(|n| devices.get(n)).cloned();
                changed = true;
            }
            let mut basis = usize::from(p.basis == Basis::Mttfd);
            if widgets::segmented(ui, &mut basis, &["B10d", "MTTFd"]) {
                p.basis = if basis == 0 {
                    Basis::B10d
                } else {
                    Basis::Mttfd
                };
                changed = true;
            }
            let mut own = p.value.is_some();
            if ui.checkbox(&mut own, "own value").changed() {
                p.value = own.then_some(0.0);
                changed = true;
            }
            if let Some(v) = p.value.as_mut() {
                changed |= ui
                    .add(
                        egui::DragValue::new(v)
                            .range(0.0..=1.0e9)
                            .speed(1.0)
                            .custom_formatter(|n, _| {
                                if n > 0.0 {
                                    format!("{n}")
                                } else {
                                    "enter a value".to_owned()
                                }
                            })
                            .custom_parser(|t| t.trim().replace(',', ".").parse().ok()),
                    )
                    .changed();
            } else {
                crate::app::dialog_ui::hint(ui, "from device");
            }
            if ui.button("Remove").clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        list.remove(i);
        changed = true;
    }
    if ui.button("Add part").clicked() {
        let n = list.len() + 1;
        list.push(PartRef::new(format!("Part {n}")));
        changed = true;
    }
    changed
}

impl NovoApp {
    /// Writes the edited functions into the project as one undo step, once
    /// nothing is being typed or dragged.
    pub(in crate::app) fn commit_safety_functions(&mut self, ctx: &egui::Context) {
        let Some(win) = self.wb.engineering.safety.as_ref() else {
            return;
        };
        if !win.bound.dirty
            || ctx.input(|i| i.pointer.any_down())
            || ctx.memory(|m| m.focused()).is_some()
        {
            return;
        }
        let list = win.bound.list.clone();
        let ok = self.store_safety_functions(&list);
        if let Some(win) = self.wb.engineering.safety.as_mut() {
            win.bound.dirty = !ok;
        }
    }

    /// Writes `list` into the project now. Used when the window closes with
    /// an edit not yet written, so a close never loses it.
    pub(in crate::app) fn store_safety_functions(&mut self, list: &[SafetyFunction]) -> bool {
        let value = encode(list);
        self.edit_project("Safety functions", |tx| {
            novo_checks::standards::set_info_property(tx, FUNCTIONS_KEY, value)
        })
    }
}

/// A list of short texts (tags or names), one row each, with Add.
fn text_list(ui: &mut egui::Ui, label: &str, list: &mut Vec<String>) -> bool {
    let mut changed = false;
    let mut remove = None;
    ui.label(label);
    for (i, e) in list.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            changed |= ui
                .add(egui::TextEdit::singleline(e).desired_width(160.0))
                .changed();
            if ui.button("Remove").clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        list.remove(i);
        changed = true;
    }
    if ui.button(format!("Add {}", label.to_lowercase())).clicked() {
        list.push(String::new());
        changed = true;
    }
    changed
}

fn text_row(ui: &mut egui::Ui, label: &str, value: &mut String) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(label);
        changed = ui
            .add(egui::TextEdit::singleline(value).desired_width(360.0))
            .changed();
    });
    changed
}

/// A number that may be absent; zero or less clears it.
fn optional_number(ui: &mut egui::Ui, label: &str, value: &mut Option<f64>, max: f64) -> bool {
    ui.label(label);
    let mut v = value.unwrap_or(0.0);
    if ui
        .add(
            novo_theme::kit::NumberField::new(&mut v)
                .range(0.0..=max)
                .decimals(4),
        )
        .changed()
    {
        *value = (v > 0.0).then_some(v);
        return true;
    }
    false
}

/// The written requirements of the function and what differs from the design.
fn spec_section(
    ui: &mut egui::Ui,
    f: &mut SafetyFunction,
    rating: &Rating,
    project: &Project,
) -> bool {
    let mut changed = false;
    if f.spec.is_none() {
        if ui.button("Write specification").clicked() {
            f.spec = Some(Spec {
                required_pl: if f.sil_route() {
                    String::new()
                } else {
                    rating.required.label().to_owned()
                },
                required_sil: f
                    .sil_route()
                    .then(|| rating.required_sil.number())
                    .filter(|n| *n > 0),
                stop_category: f.stop_category,
                reset: if f.kind == "other" && f.stop_category.is_none() {
                    String::new()
                } else {
                    f.reset.clone()
                },
                restart_on_reset: f.restart_on_reset,
                modes: vec!["automatic".to_owned()],
                ..Spec::default()
            });
            return true;
        }
        return false;
    }
    let found = safety_spec::findings(project, f, rating).unwrap_or_default();
    let title = if found.is_empty() {
        "Specification · agrees with the design".to_owned()
    } else {
        format!("Specification · {} to look at", found.len())
    };
    let sil = f.sil_route();
    let mut remove = false;
    egui::CollapsingHeader::new(title)
        .id_salt("safety_spec")
        .default_open(true)
        .show(ui, |ui| {
            let Some(spec) = f.spec.as_mut() else {
                return;
            };
            changed |= text_row(ui, "Hazard", &mut spec.hazard);
            changed |= text_row(ui, "Trigger", &mut spec.trigger);
            changed |= text_list(ui, "Input", &mut spec.inputs);
            changed |= text_list(ui, "Output", &mut spec.outputs);
            changed |= text_row(ui, "Reaction", &mut spec.reaction);
            changed |= text_row(ui, "Reaction to a fault", &mut spec.fault_reaction);
            ui.horizontal(|ui| {
                if sil {
                    let mut at = spec.required_sil.map_or(0, usize::from);
                    if novo_theme::kit::dropdown_sized(
                        ui,
                        ("safety_spec_sil", 0, 0, "sil"),
                        &mut at,
                        &["Required SIL", "SIL 1", "SIL 2", "SIL 3"],
                        120.0,
                    )
                    .1
                    {
                        spec.required_sil = (at > 0).then_some(at as u8);
                        changed = true;
                    }
                } else {
                    ui.label("Required PL");
                    changed |= choice(ui, "", &mut spec.required_pl, &["a", "b", "c", "d", "e"]);
                }
                let mut at = spec.stop_category.map_or(0, |n| usize::from(n) + 1);
                if novo_theme::kit::dropdown_sized(
                    ui,
                    ("safety_spec_stop", 0, 0, "cat"),
                    &mut at,
                    &["Stop category", "Category 0", "Category 1", "Category 2"],
                    120.0,
                )
                .1
                {
                    spec.stop_category = at.checked_sub(1).map(|n| n as u8);
                    changed = true;
                }
                changed |= choice(ui, "Reset", &mut spec.reset, &["manual", "auto"]);
                changed |= ui
                    .checkbox(&mut spec.restart_on_reset, "Restarts on reset")
                    .changed();
            });
            ui.horizontal(|ui| {
                changed |= optional_number(ui, "Response ms", &mut spec.response_ms, 1.0e6);
                changed |= optional_number(ui, "To standstill s", &mut spec.stop_time_s, 86_400.0);
                changed |= optional_number(
                    ui,
                    "Proof test months",
                    &mut spec.test_interval_months,
                    1200.0,
                );
                changed |= optional_number(ui, "Mission years", &mut spec.mission_years, 100.0);
            });
            ui.horizontal(|ui| {
                ui.label("Modes");
                for m in MODES {
                    let mut on = spec.has_mode(m);
                    if ui.checkbox(&mut on, m).changed() {
                        spec.modes.retain(|x| x != m);
                        if on {
                            spec.modes.push(m.to_owned());
                        }
                        changed = true;
                    }
                }
            });
            changed |= text_row(ui, "Priority", &mut spec.priority);
            for item in &found {
                let p = crate::theme::ui_palette();
                ui.colored_label(
                    if item.weight == Weight::Conflict {
                        p.error
                    } else {
                        p.warning
                    },
                    &item.text,
                );
            }
            ui.horizontal(|ui| {
                if ui.button("Remove specification").clicked() {
                    remove = true;
                }
            });
            crate::app::dialog_ui::explained(
                ui,
                "Written by you, not proven",
                safety_spec::DISCLAIMER,
            );
        });
    if remove {
        f.spec = None;
        changed = true;
    }
    changed
}
