//! The Calculations window (Check menu, `check.calculations`): per
//! protected circuit the cable rating, voltage drop, breaking capacity,
//! short circuit, disconnection and protective-conductor results with the
//! numbers and the standard clause, the smallest passing section when a
//! circuit fails, the motor starters sized from their current and the
//! panel's short-circuit rating. The numbers come from
//! [`novo_checks::calc_view`]; this file only draws them.
//!
//! The ampacity tables are planning values until the engineer loads their
//! licensed copy, and the window says so at the top.

use std::fmt::Write as _;

use eframe::egui;
use novo_checks::calc::Rule;
use novo_checks::calc::circuit::{Row, Status};
use novo_checks::calc::starter::{Coordination, Scheme};
use novo_checks::calc::tables::TableSet;
use novo_checks::calc_view::{self, CalcSheet, CircuitEntry, StarterChoice, StarterEntry};
use novo_core::AnyId;
use novo_xref::Place;

use super::model_labels::{Model, badge};
use super::{Level, NovoApp};

pub(in crate::app) mod assembly_heat;
pub(in crate::app) mod busbar;
pub(in crate::app) mod energy;
pub(in crate::app) mod mechanical;
pub(in crate::app) mod power_quality;

/// The line that names the check behind the suggested section.
fn decided_text(entry: &calc_view::CircuitEntry) -> Option<String> {
    let (below, failed) = entry.decided_by.as_ref()?;
    Some(format!(
        "Decided by {}: {} mm² would still fail it",
        failed.join(" and ").to_lowercase(),
        amount(*below)
    ))
}

#[cfg(test)]
mod window_tests;
#[cfg(test)]
mod wrap_tests;

/// What the window remembers between frames.
#[derive(Debug, Default)]
pub(super) struct CalcWindow {
    tab: usize,
    choice: StarterChoice,
    only_issues: bool,
    /// Inputs of the Mechanical tab.
    mech: mechanical::MechState,
    power: power_quality::PowerState,
    /// The sheet for a project revision and starter choice.
    cache: Option<(u64, StarterChoice, CalcSheet)>,
    impedance: super::calc_busbar::BusbarState,
    busbar: busbar::BusbarForm,
    busbar_cache: Option<(busbar::BusbarForm, busbar::BusbarReport)>,
    assembly: assembly_heat::AssemblyForm,
    energy: energy::EnergyForm,
    /// The licensed cable tables loaded into this window (none: built-in
    /// planning values), and why the last file was refused.
    tables: Option<TableSet>,
    table_error: Option<String>,
}

/// Reads a licensed cable-table CSV (the `kopercad-cli calc --tables` format).
/// A refusal names the file and the line.
pub(super) fn read_tables(path: &std::path::Path) -> Result<TableSet, String> {
    let csv = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let name = path.file_name().map_or_else(
        || "licensed tables".to_owned(),
        |n| n.to_string_lossy().into_owned(),
    );
    TableSet::builtin()
        .with_csv(&format!("licensed copy {name}"), &csv)
        .map_err(|e| format!("{}: {e}", path.display()))
}

impl CalcWindow {
    /// The Assembly heat form as the user left it in this window.
    pub(in crate::app) fn assembly_form(&self) -> &assembly_heat::AssemblyForm {
        &self.assembly
    }

    #[cfg(test)]
    pub(in crate::app) fn assembly_form_mut(&mut self) -> &mut assembly_heat::AssemblyForm {
        &mut self.assembly
    }

    /// The sheet last built, for tests.
    #[cfg(test)]
    pub(super) fn sheet(&self) -> Option<&CalcSheet> {
        self.cache.as_ref().map(|(_, _, s)| s)
    }
}

const TABS: [&str; 9] = [
    "Circuits",
    "Motor starters",
    "Panel SCCR",
    "Busbar impedance",
    "Mechanical",
    "Busbar heat",
    "Assembly heat",
    "Energy",
    "Power quality",
];

/// The warning every calculation view carries.
pub(super) const PLANNING_NOTE: &str = "Ampacity tables and defaults are planning values, not checked against the standard. Read the clauses in your licensed copy before relying on a number.";

fn status_label(status: Status) -> (&'static str, egui::Color32) {
    match status {
        Status::Pass => ("Pass", crate::theme::ui_palette().success),
        Status::Fail => ("Fail", crate::theme::ui_palette().error),
        Status::Warning => ("Warning", crate::theme::ui_palette().warning),
        Status::Unknown => ("Unknown", crate::theme::ui_palette().warning),
    }
}

fn amount(value: f64) -> String {
    if (value - value.round()).abs() < 0.005 {
        format!("{}", value.round())
    } else {
        format!("{value:.2}")
    }
}

/// The kind of model number a row rests on: the cable rating and the voltage
/// drop both read the ampacity and resistance tables, which are planning values.
fn row_model(row: &Row) -> Option<Model> {
    matches!(row.rule, Rule::CableRating | Rule::VoltageDrop).then_some(Model::Ampacity)
}

fn row_numbers(row: &Row) -> String {
    match (row.value, row.limit) {
        (Some(v), Some(l)) => format!("{} / {} {}", amount(v), amount(l), row.unit),
        (Some(v), None) => format!("{} {}", amount(v), row.unit),
        _ => String::new(),
    }
}

/// Questions about a circuit that have no answer, in one that fails none.
fn open_checks(entry: &CircuitEntry) -> usize {
    match &entry.report {
        Some(r) if !r.has_failure() => {
            r.rows
                .iter()
                .filter(|x| x.status == Status::Unknown)
                .count()
                + entry.unchecked.len()
        }
        _ => 0,
    }
}

/// `3 circuits, 0 failing, 1 needs inputs`: a circuit that cannot be
/// calculated yet is not "passing", and Issues may still flag it.
fn circuits_line(sheet: &CalcSheet) -> String {
    let mut text = format!(
        "{} circuits, {} failing",
        sheet.circuits.len(),
        sheet.failing()
    );
    match sheet.needing_inputs() {
        0 => {}
        1 => text.push_str(", 1 needs inputs"),
        n => text.push_str(&format!(", {n} need inputs")),
    }
    // Nothing failed, but not every question could be answered (B7-31).
    let unknown = sheet.circuits.iter().filter(|c| open_checks(c) > 0).count();
    if unknown > 0 {
        text.push_str(&format!(", {unknown} not fully checked"));
    }
    text
}

fn circuit_summary(entry: &CircuitEntry) -> String {
    let wire = if entry.wire_label.is_empty() {
        String::new()
    } else {
        format!(" · {}", entry.wire_label)
    };
    match &entry.report {
        None if entry.missing.is_empty() => format!("{}{wire} · needs inputs", entry.tag),
        None => format!(
            "{}{wire} · needs inputs: {}",
            entry.tag,
            entry.missing.join(", ")
        ),
        Some(r) => {
            let fails = r.failures().count();
            let unknown = r
                .rows
                .iter()
                .filter(|x| x.status == Status::Unknown)
                .count();
            let state = if fails > 0 {
                format!("{fails} failing")
            } else if !entry.unchecked.is_empty() {
                format!("{} wires not checked", entry.unchecked.len())
            } else if unknown > 0 {
                format!("{unknown} unknown")
            } else {
                "all pass".to_owned()
            };
            format!("{}{wire} · {state}", entry.tag)
        }
    }
}

/// The whole sheet as plain text, for pasting into a report.
pub(super) fn sheet_text(sheet: &CalcSheet) -> String {
    let mut out = String::from("Calculations\n");
    let _ = writeln!(out, "{PLANNING_NOTE}");
    let _ = writeln!(out, "{}", sheet.tables);
    match &sheet.supply {
        Some(s) => {
            let _ = writeln!(out, "Supply: {s}");
        }
        None => out.push_str("Supply: not stated\n"),
    }
    for m in &sheet.missing {
        let _ = writeln!(out, "Missing: {m}");
    }
    for c in &sheet.circuits {
        out.push('\n');
        for line in &c.unchecked {
            let _ = writeln!(out, "{}: not checked: {line}", c.tag);
        }
        match &c.report {
            Some(r) => {
                let _ = write!(out, "{}", r.to_text());
                for row in &r.rows {
                    let clause = calc_view::clause(row.title);
                    let model =
                        row_model(row).map_or(String::new(), |m| format!(" ({})", m.label()));
                    if !clause.is_empty() {
                        let _ = writeln!(out, "    {}: {clause}{model}", row.title);
                    }
                }
                match c.smallest_section_mm2 {
                    Some(Some(s)) => {
                        let _ = writeln!(out, "  Smallest passing section: {} mm²", amount(s));
                        if let Some(why) = decided_text(c) {
                            let _ = writeln!(out, "  {why}");
                        }
                    }
                    Some(None) => out.push_str(
                        "  No listed section passes: change the device, the length or the method\n",
                    ),
                    None => {}
                }
            }
            None => {
                let _ = writeln!(out, "Circuit {} (not judged)", c.tag);
            }
        }
        for m in &c.missing {
            let _ = writeln!(out, "  Missing: {m}");
        }
    }
    for s in &sheet.starters {
        let _ = writeln!(out, "\nMotor starter {}", s.tag);
        match &s.result {
            Some(Ok(p)) => {
                let _ = writeln!(
                    out,
                    "  Ie {} A; short-circuit device {}; contactor {}; overload {}; cable {} mm² (PE {} mm²)",
                    amount(p.motor_current_a),
                    p.short_circuit.id,
                    p.contactor.id,
                    p.overload.id,
                    amount(p.cable_mm2),
                    amount(p.pe_mm2)
                );
            }
            Some(Err(e)) => {
                for r in &e.reasons {
                    let _ = writeln!(out, "  No proposal: {r}");
                }
            }
            None => {}
        }
        for m in &s.missing {
            let _ = writeln!(out, "  Missing: {m}");
        }
    }
    let p = &sheet.panel;
    let _ = writeln!(
        out,
        "\nPanel SCCR: {}",
        p.result
            .panel_ka
            .map_or("unknown".to_owned(), |k| format!("{} kA", amount(k)))
    );
    if let Some(a) = p.available_ka {
        let _ = writeln!(out, "  Available at the supply: {} kA", amount(a));
    }
    for n in &p.result.notes {
        let _ = writeln!(out, "  {n}");
    }
    out
}

impl NovoApp {
    pub(super) fn toggle_calculations(&mut self) {
        if self.wb.engineering.calculations.take().is_none() && self.is_open() {
            self.wb.engineering.calculations = Some(CalcWindow::default());
        }
    }

    pub(super) fn calculations_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.calculations.take() else {
            return;
        };
        let Some(doc) = self.backend.document() else {
            return;
        };
        let project = doc.project();
        let revision = project.revision();
        if win
            .cache
            .as_ref()
            .is_none_or(|(r, c, _)| *r != revision || *c != win.choice)
        {
            let sheet = calc_view::calc_sheet(
                project,
                &project.netlist(),
                win.choice,
                &win.tables.clone().unwrap_or_else(TableSet::builtin),
            );
            win.cache = Some((revision, win.choice, sheet));
        }
        let mut open = true;
        let mut go: Option<Vec<AnyId>> = None;
        let mut copy: Option<String> = None;
        let mut to_inputs = false;
        let mut simulate: Option<novo_core::DeviceId> = None;
        let mut tables_action = TablesAction::None;
        let mut tab_rects: Vec<egui::Rect> = Vec::new();
        let mut energy_edits: Vec<energy::Edit> = Vec::new();
        let tab_before = win.tab;
        if let Some((_, _, sheet)) = win.cache.clone() {
            super::panel::dialog(ctx, "Calculations", [760.0, 620.0])
                .open(super::panel::esc(ctx, &mut open))
                .show(ctx, |ui| {
                    super::window_help::add(
                        ctx,
                        "Every number here is a model: copper at its working temperature, built-in ampacity tables and planning reactances. Numbers tagged (planning value) are not read from the licensed standards; load your licensed tables (Load licensed tables...) to replace them for this window; the Issues list still uses the built-in ones. The Electrical inputs button sets the supply, limits and loads these rows use.",
                    );
                    header(ui, &sheet, &mut to_inputs, &mut copy);
                    let docked = super::panel::is_docked(ui.ctx(), "Calculations");
                    if docked {
                        // Short pane under a card: the table loader folds away (the planning-value
                        // warning stays), W29630-a.
                        egui::CollapsingHeader::new("Table sources")
                            .id_salt("calc_table_sources")
                            .show(ui, |ui| {
                                tables_action = tables_row(
                                    ui,
                                    win.tables.is_some(),
                                    win.table_error.as_deref(),
                                );
                            });
                    } else {
                        tables_action =
                            tables_row(ui, win.tables.is_some(), win.table_error.as_deref());
                    }
                    ui.separator();
                    tab_rects = novo_theme::widgets::tabs_with_rects(ui, &mut win.tab, &TABS).1;
                    ui.add_space(4.0);
                    let mut tab_body = |ui: &mut egui::Ui| match win.tab {
                        0 => circuits(ui, &sheet, &mut win.only_issues, &mut go),
                        1 => starters(ui, &sheet, &mut win.choice, &mut simulate),
                        2 => panel(ui, &sheet),
                        3 => super::calc_busbar::busbar_tab(ui, &mut win.impedance),
                        4 => mechanical::mechanical(
                            ui,
                            &mut win.mech,
                            sheet.panel.available_ka,
                            &mut copy,
                        ),
                        6 => assembly_heat::tab(ui, project, &mut win.assembly, &mut copy),
                        7 => {
                            energy_edits =
                                energy::tab(ui, project, &mut win.energy, &mut copy);
                        }
                        8 => power_quality::tab(
                            ui,
                            project,
                            sheet.voltage_v,
                            &mut win.power,
                            sheet.panel.available_ka,
                            &mut copy,
                        ),
                        _ => busbar::tab(
                            ui,
                            &mut win.busbar,
                            &mut win.busbar_cache,
                            &mut copy,
                        ),
                    };
                    // Docked, the pane scrolls the whole window. A scroll area of its own inside that
                    // one was left a strip a few rows high in a small window.
                    if docked {
                        // A tab just chosen starts at its rows, not at the header above them.
                        if win.tab != tab_before {
                            ui.scroll_to_cursor(Some(egui::Align::TOP));
                        }
                        tab_body(ui);
                    } else {
                        egui::ScrollArea::vertical().show(ui, tab_body);
                    }
                });
        }
        for (i, (rect, (id, label))) in tab_rects
            .iter()
            .zip([
                ("calc.tab.circuits", "Circuits tab"),
                ("calc.tab.starters", "Motor starters tab"),
                ("calc.tab.sccr", "Panel SCCR tab"),
                ("calc.tab.busbar_impedance", "Busbar impedance tab"),
                ("calc.tab.mechanical", "Mechanical tab"),
                ("calc.tab.busbar_heat", "Busbar heat tab"),
                ("calc.tab.assembly_heat", "Assembly heat tab"),
                ("calc.tab.energy", "Energy tab"),
                ("calc.tab.power_quality", "Power quality tab"),
            ])
            .enumerate()
        {
            self.anchor_clicked(id, *rect, label, win.tab != tab_before && win.tab == i);
        }
        match tables_action {
            TablesAction::None => {}
            TablesAction::Builtin => {
                win.tables = None;
                win.table_error = None;
                win.cache = None;
            }
            TablesAction::Load => {
                let dialog = crate::dialogs::FileDialog::new()
                    .set_title("Load licensed cable tables (CSV)")
                    .add_filter("Cable tables", &["csv", "txt"]);
                if let Some(path) = dialog.pick_file() {
                    match read_tables(&path) {
                        Ok(set) => {
                            win.tables = Some(set);
                            win.table_error = None;
                            win.cache = None;
                        }
                        Err(e) => win.table_error = Some(e),
                    }
                }
            }
        }
        for (key, value) in energy_edits {
            self.edit_project("Set energy figure", |tx| {
                novo_checks::standards::set_info_property(tx, key, value)
            });
        }
        if let Some(text) = copy {
            ctx.copy_text(text);
            self.message(Level::Info, "Calculations copied as text");
        }
        if let Some(marks) = go {
            self.go_to_marks(&marks);
        }
        if to_inputs {
            self.toggle_electrical_open();
        }
        if let Some(device) = simulate {
            let motor = self.backend.document().and_then(|d| {
                d.project()
                    .symbols()
                    .find(|s| novo_sim::is_motor(s) && s.device() == Some(device))
                    .map(|s| s.id)
            });
            if let Some(motor) = motor {
                self.open_motor_start_for(motor);
            }
        }
        if open {
            self.wb.engineering.calculations = Some(win);
        }
    }

    /// Opens the Electrical inputs window if it is not already open.
    pub(super) fn toggle_electrical_open(&mut self) {
        if self.wb.engineering.electrical.is_none() {
            self.learn_command("check.electrical_inputs");
            self.toggle_electrical();
        }
    }

    /// Shows the first of `marks` that is drawn on a page.
    pub(super) fn go_to_marks(&mut self, marks: &[AnyId]) {
        for id in marks {
            let place = match id {
                AnyId::Device(device) => self.device_main(*device),
                AnyId::Wire(wire) => self
                    .backend
                    .document()
                    .and_then(|d| d.project().wire(*wire))
                    .map(|w| Place {
                        page: w.page,
                        symbol: None,
                    }),
                _ => None,
            };
            if let Some(place) = place {
                self.jump(place, true);
                return;
            }
        }
        self.message(Level::Info, "That circuit is not drawn on a page");
    }
}

enum TablesAction {
    None,
    Load,
    Builtin,
}

/// The row under the header: load licensed cable tables, or go back to the
/// built-in ones; a refused file says which line to fix.
fn tables_row(ui: &mut egui::Ui, loaded: bool, error: Option<&str>) -> TablesAction {
    let mut action = TablesAction::None;
    ui.horizontal_wrapped(|ui| {
        if ui.button("Load licensed tables...").clicked() {
            action = TablesAction::Load;
        }
        if loaded && ui.button("Built-in tables").clicked() {
            action = TablesAction::Builtin;
        }
    });
    if let Some(e) = error {
        // A triangle and the refusal (it names the line); no red sentence.
        super::flags::shell::inline_flag(
            ui,
            true,
            false,
            e,
            "The file was not loaded; the tables in use did not change.",
        );
    }
    action
}

fn header(ui: &mut egui::Ui, sheet: &CalcSheet, to_inputs: &mut bool, copy: &mut Option<String>) {
    ui.horizontal_wrapped(|ui| {
        match &sheet.supply {
            Some(s) => ui.label(format!("Supply: {s}")),
            None => ui.colored_label(
                crate::theme::ui_palette().warning,
                "Supply not stated: nothing can be judged.",
            ),
        };
        if ui.button("Electrical inputs...").clicked() {
            *to_inputs = true;
        }
        if ui.button("Copy as text").clicked() {
            *copy = Some(sheet_text(sheet));
        }
        if ui
            .button("Copy calculation report")
            .on_hover_text("Every input, formula and result of every circuit, as Markdown")
            .clicked()
        {
            *copy = Some(novo_checks::calc_report::calculation_report(sheet));
        }
    });
    if sheet.planning_values {
        ui.colored_label(crate::theme::ui_palette().warning, PLANNING_NOTE);
    }
    // Where the card is short (docked under a lesson), the table sources fold away so the
    // circuit rows stay on screen (B7-277). The planning-value warning above stays.
    if ui.clip_rect().height() < 420.0 {
        egui::CollapsingHeader::new("Tables used")
            .id_salt("calc_tables_used")
            .show(ui, |ui| {
                ui.weak(&sheet.tables);
            });
    } else {
        ui.weak(&sheet.tables);
    }
    for m in &sheet.missing {
        ui.colored_label(crate::theme::ui_palette().warning, format!("Missing: {m}"));
    }
}

fn circuits(
    ui: &mut egui::Ui,
    sheet: &CalcSheet,
    only_issues: &mut bool,
    go: &mut Option<Vec<AnyId>>,
) {
    if sheet.circuits.is_empty() {
        super::dialog_ui::explained(
            ui,
            "No protection device drawn",
            "No fuse, breaker or motor protection device is drawn yet. A circuit is a protective device with the wires behind it.",
        );
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(circuits_line(sheet));
        ui.checkbox(only_issues, "Only circuits with a problem or missing input");
    });
    for entry in &sheet.circuits {
        let issue = entry.report.as_ref().is_none_or(|r| !r.all_pass())
            || !entry.missing.is_empty()
            || !entry.unchecked.is_empty();
        if *only_issues && !issue {
            continue;
        }
        let failing = entry.report.as_ref().is_some_and(|r| r.has_failure());
        let title = egui::RichText::new(circuit_summary(entry));
        let title = if failing {
            title.color(crate::theme::ui_palette().error)
        } else {
            title
        };
        egui::CollapsingHeader::new(title)
            .id_salt(("calc_circuit", entry.device))
            .default_open(failing)
            .show(ui, |ui| circuit_body(ui, entry, go));
    }
}

fn circuit_body(ui: &mut egui::Ui, entry: &CircuitEntry, go: &mut Option<Vec<AnyId>>) {
    if ui.small_button("Show on the drawing").clicked() {
        *go = Some(calc_view::marks(entry));
    }
    if let Some(report) = &entry.report {
        // Not a grid: a grid wraps each explanation at the width of its
        // column, a narrow strip in a wide window (build 8 walk).
        for (at, row) in report.rows.iter().enumerate() {
            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                let (label, color) = status_label(row.status);
                ui.colored_label(color, label);
                ui.label(row.title);
                if let Some(model) = row_model(row) {
                    badge(ui, model);
                }
                // An empty label in a wrapped row sends the clause back to
                // the left edge, on top of the status word.
                let numbers = row_numbers(row);
                if !numbers.is_empty() {
                    ui.label(numbers);
                }
                ui.weak(calc_view::clause(row.title));
            });
            ui.indent(("calc_row_text", entry.device, at), |ui| {
                ui.add(egui::Label::new(&row.text).wrap());
            });
        }
        if let Some(iz) = report.iz_a {
            ui.horizontal(|ui| {
                ui.label(format!("Cable rating Iz: {} A", amount(iz)));
                badge(ui, Model::Ampacity);
            });
        }
        if let Some(f) = &report.at_device {
            ui.horizontal(|ui| {
                ui.label(format!(
                    "Short-circuit current at the device: {} kA (3-phase, max)",
                    amount(f.ik3_max_a / 1000.0)
                ));
                badge(ui, Model::Ampacity);
            });
        }
        if let Some(f) = &report.at_load {
            let min = f
                .ik1_min_a
                .map_or("unknown".to_owned(), |a| format!("{} A", amount(a)));
            ui.horizontal(|ui| {
                ui.label(format!(
                    "At the cable end: {} kA max, earth fault min {min}",
                    amount(f.ik3_max_a / 1000.0)
                ));
                badge(ui, Model::Ampacity);
            });
        }
        match (entry.smallest_section_mm2, entry.section_mm2) {
            (Some(Some(s)), Some(now)) => {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        crate::theme::ui_palette().warning,
                        format!(
                            "Smallest passing section: {} mm² (now {} mm²)",
                            amount(s),
                            amount(now)
                        ),
                    );
                    badge(ui, Model::Ampacity);
                });
                if let Some(why) = decided_text(entry) {
                    ui.weak(why);
                }
            }
            (Some(None), _) => {
                crate::app::dialog_ui::wrapped_line(
                    ui,
                    crate::theme::ui_palette().error,
                    "No listed section passes: change the device, the length or the installation.",
                );
            }
            _ => {}
        }
        if entry.judged_wires > 1 {
            ui.weak(format!(
                "{} wires behind this device had the data to be judged; the worst is shown.",
                entry.judged_wires
            ));
        }
        if !report.assumptions.is_empty() {
            egui::CollapsingHeader::new("Assumed")
                .id_salt(("calc_assumed", entry.device))
                .show(ui, |ui| {
                    for a in &report.assumptions {
                        ui.weak(format!("- {a}"));
                    }
                });
        }
    }
    for w in &entry.unchecked {
        ui.label(format!("Not checked: {w}"));
    }
    if entry.report.is_none() {
        ui.weak("Not calculated yet");
        super::window_help::note(
            ui,
            "Check > Issues can still list a problem for this device, found with planning values; the missing inputs make the calculation exact.",
        );
    }
    for m in &entry.missing {
        ui.colored_label(crate::theme::ui_palette().warning, format!("Missing: {m}"));
    }
}

fn starters(
    ui: &mut egui::Ui,
    sheet: &CalcSheet,
    choice: &mut StarterChoice,
    simulate: &mut Option<novo_core::DeviceId>,
) {
    ui.horizontal(|ui| {
        ui.label("Protection");
        let choices = [
            (
                Scheme::FuseContactorRelay,
                "gG fuse, contactor, overload relay",
            ),
            (
                Scheme::MotorBreakerContactor,
                "motor protection breaker, contactor",
            ),
        ];
        novo_theme::kit::dropdown_of_sized(ui, "calc_scheme", &mut choice.scheme, &choices, 280.0);
        ui.label("Coordination");
        ui.selectable_value(&mut choice.coordination, Coordination::Type1, "Type 1");
        ui.selectable_value(&mut choice.coordination, Coordination::Type2, "Type 2");
    });
    super::dialog_ui::explained(
        ui,
        "Sizing basis: generic ratings, maker tables not loaded",
        "Sized from the motor's nameplate current with generic ratings (IEC 60947-4-1). Maker coordination tables are not loaded, so those points stay open.",
    );
    if sheet.starters.is_empty() {
        ui.label("No motor is drawn yet.");
    }
    for s in &sheet.starters {
        starter(ui, s, simulate);
    }
}

fn starter(ui: &mut egui::Ui, s: &StarterEntry, simulate: &mut Option<novo_core::DeviceId>) {
    egui::CollapsingHeader::new(s.tag.to_string())
        .id_salt(("calc_starter", s.motor))
        .default_open(true)
        .show(ui, |ui| {
            if let Some(start) = &s.starting {
                starting(ui, start, simulate);
                ui.add_space(4.0);
                ui.strong("Starter");
            }
            match &s.result {
                Some(Ok(p)) => {
                    ui.label(format!("Motor current Ie: {} A", amount(p.motor_current_a)));
                    for (what, c) in [
                        ("Short-circuit device", &p.short_circuit),
                        ("Contactor", &p.contactor),
                        ("Overload", &p.overload),
                    ] {
                        ui.label(format!("{what}: {} ({})", c.id, c.why));
                    }
                    ui.label(format!(
                        "Cable: {} mm², protective conductor {} mm²",
                        amount(p.cable_mm2),
                        amount(p.pe_mm2)
                    ));
                    for u in &p.unresolved {
                        ui.colored_label(crate::theme::ui_palette().warning, u);
                    }
                    for a in &p.assumptions {
                        ui.weak(format!("- {a}"));
                    }
                }
                Some(Err(e)) => {
                    for r in &e.reasons {
                        ui.colored_label(
                            crate::theme::ui_palette().error,
                            format!("No proposal: {r}"),
                        );
                    }
                }
                None => {}
            }
            for n in &s.notes {
                ui.weak(format!("- {}", crate::app::inspector::with_field_names(n)));
            }
            for m in &s.missing {
                ui.colored_label(crate::theme::ui_palette().warning, format!("Missing: {m}"));
            }
        });
}

/// The starting methods side by side with the voltage dip each causes (estimate).
fn starting(
    ui: &mut egui::Ui,
    start: &novo_checks::motor_start::StartEntry,
    simulate: &mut Option<novo_core::DeviceId>,
) {
    let palette = crate::theme::ui_palette();
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.strong("Starting (estimate)");
        if ui
            .small_button("Simulate start")
            .on_hover_text("Run this motor starting in the simulation")
            .clicked()
        {
            *simulate = Some(start.motor);
        }
    });
    egui::Grid::new(("calc_starting", start.motor))
        .striped(true)
        .num_columns(10)
        .show(ui, |ui| {
            for h in [
                "Method",
                "Line current",
                "Busbar",
                "Dip",
                "Motor V",
                "Torque",
                "Start time",
                "Rotor heat",
                "Starts/h",
                "Result",
            ] {
                ui.weak(h);
            }
            ui.end_row();
            for o in &start.compared {
                let chosen = o.method.key() == start.chosen.method.key();
                let label = format!(
                    "{}{}",
                    if chosen { "\u{25b6} " } else { "" },
                    o.method.label()
                );
                ui.label(label);
                ui.label(format!("{:.1}x ({} A)", o.line_x_in, amount(o.line_a)));
                ui.label(format!("{:.1} %", o.bus_pct));
                ui.label(format!("{:.1} %", o.dip_pct));
                ui.label(format!("{:.0} %", o.motor_pct));
                ui.label(format!("{:.0} %", o.torque_pct));
                match o.run.as_ref() {
                    Some(r) if r.reached => ui.label(format!("{:.1} s", r.time_s)),
                    Some(r) => ui.label(format!("stalls at {:.0} %", r.stall_pct.unwrap_or(0.0))),
                    None => ui.label(""),
                };
                ui.label(
                    o.run
                        .as_ref()
                        .and_then(|r| r.heat_ratio)
                        .map_or(String::new(), |h| format!("{:.0} %", h * 100.0)),
                );
                match o.heating.as_ref() {
                    Some(h) => {
                        let text = match h.permissible {
                            Some(n) if n >= novo_checks::calc::start_heat::MAX_SEARCH => {
                                format!("{n:.0}+")
                            }
                            Some(n) => format!("{n:.0}"),
                            None => "<1".to_owned(),
                        };
                        ui.label(text).on_hover_text(format!(
                            "Most starts per hour the winding takes (class {}, {:.0} \u{b0}C ambient, estimate)",
                            h.class.label(),
                            h.ambient_c
                        ));
                    }
                    None => {
                        ui.label("");
                    }
                }
                if o.ok() {
                    let best = !start.drive_fed
                        && start.recommended.is_some_and(|m| m.key() == o.method.key());
                    ui.colored_label(
                        palette.success,
                        if best {
                            "\u{2713} Passes, simplest"
                        } else {
                            "\u{2713} Passes"
                        },
                    );
                } else {
                    let why: Vec<&str> = o
                        .faults
                        .iter()
                        .map(|f| match f {
                            novo_checks::calc::start::Fault::Dip => "Dip above limit",
                            novo_checks::calc::start::Fault::BusLow => "Busbar below limit",
                            novo_checks::calc::start::Fault::Torque => "Torque too low",
                            novo_checks::calc::start::Fault::Branch => "Branch below limit",
                            novo_checks::calc::start::Fault::Stall => "Does not reach speed",
                            novo_checks::calc::start::Fault::Heat => "Rotor too hot",
                            novo_checks::calc::start::Fault::Spike => "Changeover spike",
                            novo_checks::calc::start::Fault::Starts => "Too many starts",
                        })
                        .collect();
                    ui.horizontal(|ui| {
                        let tri = crate::app::flags::inline::triangle(
                            ui,
                            novo_flags::Severity::Yellow,
                            false,
                            &why.join(", "),
                        );
                        crate::app::flags::inline::detail_popup(&tri, &[]);
                        ui.label(why.join(", "));
                    });
                }
                ui.end_row();
            }
        });
    if let Some(h) = start.chosen.heating.as_ref()
        && h.starts_per_hour > 1.0 - 1e-9
        && start
            .notes
            .iter()
            .all(|n| !n.starts_with("starts per hour not stated"))
    {
        ui.add_space(2.0);
        ui.label(format!(
            "{:.0} starts per hour: winding {:.0} \u{b0}C after a start (limit {:.0} \u{b0}C, class {}), {:.0} \u{b0}C before; one start adds {:.1} K (estimate)",
            h.starts_per_hour,
            h.peak_c,
            h.limit_c,
            h.class.label(),
            h.before_c,
            h.step_k
        ));
    }
    if let Some(sp) = start.chosen.spike.as_ref() {
        ui.add_space(2.0);
        ui.label(format!(
            "Changeover to delta{}: up to {:.1}x rated ({} A), busbar {:.1} %, dip {:.1} %",
            if sp.closed {
                " (closed transition)"
            } else {
                ""
            },
            sp.line_x_in,
            amount(sp.line_a),
            sp.bus_pct,
            sp.dip_pct
        ));
    }
    if !start.branches.is_empty() {
        ui.add_space(2.0);
        ui.weak("Other branches while it starts");
        egui::Grid::new(("calc_start_branches", start.motor))
            .num_columns(4)
            .show(ui, |ui| {
                for b in start.branches.iter().take(4) {
                    ui.label(&b.tag);
                    ui.label(format!("{:.1} %", b.pct));
                    ui.label(format!("dip {:.1} %", b.dip_pct));
                    if b.ok {
                        ui.label("");
                    } else {
                        let tri = crate::app::flags::inline::triangle(
                            ui,
                            novo_flags::Severity::Yellow,
                            false,
                            "Below the contactor level",
                        );
                        crate::app::flags::inline::detail_popup(&tri, &[]);
                    }
                    ui.end_row();
                }
            });
    }
    if start.recommended.is_none() {
        ui.horizontal(|ui| {
            crate::app::flags::inline::triangle(
                ui,
                novo_flags::Severity::Yellow,
                false,
                "No method passes the limits",
            );
            ui.label("No method passes the limits");
        });
    }
    ui.weak(format!(
        "Limits: dip {:.0} %, busbar {:.0} %",
        start.limits.max_dip_pct, start.limits.min_bus_pct
    ));
    for n in &start.notes {
        ui.weak(format!("- {}", crate::app::inspector::with_field_names(n)));
    }
}

fn panel(ui: &mut egui::Ui, sheet: &CalcSheet) {
    let p = &sheet.panel;
    ui.label(format!(
        "{} power components counted in one series chain (branch limiting is not credited); the default table applies to components without a stated rating.",
        p.components
    ));
    match p.result.panel_ka {
        Some(k) => {
            ui.heading(format!("Panel SCCR {} kA", amount(k)));
        }
        None => {
            ui.heading("Panel SCCR unknown");
        }
    }
    if let Some(l) = &p.result.limiting {
        ui.label(format!(
            "Limited by {} at {} kA ({})",
            l.component,
            amount(l.ka),
            l.basis
        ));
    }
    if let Some(a) = p.available_ka {
        let (text, color) = match p.fit {
            Some(true) => ("covers", crate::theme::ui_palette().success),
            Some(false) => ("is BELOW", crate::theme::ui_palette().error),
            None => (
                "cannot be compared with",
                crate::theme::ui_palette().warning,
            ),
        };
        ui.colored_label(
            color,
            format!(
                "The panel {text} the {} kA available at the supply.",
                amount(a)
            ),
        );
    } else {
        ui.colored_label(
            crate::theme::ui_palette().warning,
            "Available short-circuit current not stated: enter it in Electrical inputs.",
        );
    }
    if let Some(m) = p.marked_ka {
        ui.label(format!("Rating marked on the panel: {} kA", amount(m)));
    }
    if !p.result.defaulted.is_empty() {
        ui.weak(format!(
            "Rated by default table (replace with marked sccr_ka): {}",
            p.result.defaulted.join(", ")
        ));
    }
    if !p.result.unknown.is_empty() {
        ui.colored_label(
            crate::theme::ui_palette().warning,
            format!("No rating known: {}", p.result.unknown.join(", ")),
        );
    }
    for n in &p.result.notes {
        ui.weak(n);
    }
    ui.weak(&p.result.table);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_drop_empty_decimals() {
        assert_eq!(amount(16.0), "16");
        assert_eq!(amount(2.5), "2.50");
        assert_eq!(amount(9.0001), "9");
    }

    #[test]
    fn the_planning_note_is_always_available_to_the_views() {
        assert!(PLANNING_NOTE.contains("planning values"));
    }

    fn entry(missing: &[&str]) -> CircuitEntry {
        CircuitEntry {
            device: novo_core::DeviceId(1),
            tag: "=A1+CAB-F1".into(),
            wire: None,
            wire_label: String::new(),
            judged_wires: 0,
            unchecked: Vec::new(),
            missing: missing.iter().map(|m| (*m).to_owned()).collect(),
            report: None,
            smallest_section_mm2: None,
            decided_by: None,
            design: None,
            section_mm2: None,
        }
    }

    #[test]
    fn the_header_counts_circuits_with_checks_that_have_no_answer() {
        let mut checked = entry(&[]);
        let row = Row {
            rule: Rule::CableRating,
            title: "Overload",
            status: Status::Unknown,
            value: None,
            limit: None,
            unit: "A",
            text: String::new(),
        };
        checked.report = Some(novo_checks::calc::circuit::CircuitReport {
            iz_factors: None,
            name: String::new(),
            rows: vec![row],
            at_device: None,
            at_load: None,
            assumptions: Vec::new(),
            tables: String::new(),
            iz_a: None,
        });
        let mut sheet = sheet_of(vec![checked, entry(&["length_m"])]);
        assert_eq!(
            circuits_line(&sheet),
            "2 circuits, 0 failing, 1 needs inputs, 1 not fully checked"
        );
        sheet.circuits.clear();
        assert_eq!(circuits_line(&sheet), "0 circuits, 0 failing");
    }

    fn sheet_of(circuits: Vec<CircuitEntry>) -> CalcSheet {
        let project = novo_core::Project::default();
        let mut sheet = calc_view::calc_sheet(
            &project,
            &project.netlist(),
            StarterChoice::default(),
            &TableSet::builtin(),
        );
        sheet.circuits = circuits;
        sheet
    }

    #[test]
    fn a_circuit_that_needs_inputs_says_which_and_the_header_counts_it() {
        let e = entry(&["length_m", "breaking_capacity_ka"]);
        assert_eq!(
            circuit_summary(&e),
            "=A1+CAB-F1 · needs inputs: length_m, breaking_capacity_ka"
        );
        assert_eq!(circuit_summary(&entry(&[])), "=A1+CAB-F1 · needs inputs");
    }
}
