//! Variants and generated engineering in the app (docs/design/variants.md).
//!
//! - **Project options and variants** (Ctrl+K `options`, or `variant <name>`):
//!   the machine's options (with or without a conveyor, 400 V or 480 V), the
//!   conditions that tie pages and devices to them, named variants, and what the
//!   current choice includes: pages, devices and the bill of materials, with
//!   an exact "what does this add" against any variant. *Export PDF of a
//!   variant* writes the documents of one machine without touching the project.
//! - **Generate pages from a spec sheet** (Ctrl+K `generate`): pick a `.xlsx`
//!   or CSV with one row per macro placement, see every page and tag it would
//!   make and every problem with its line, then generate as one undo step.
//!   *Export the spec sheet* writes the same sheet back from the project, so
//!   Excel can edit it and the pages regenerate.
//!
//! The engines are `novo_workflow::{options, parametric, generate, expr}`;
//! this file is the thin window around them.

use std::collections::BTreeMap;
use std::path::PathBuf;

use eframe::egui;
use novo_core::{AnyId, Project, Value};
use novo_interop::sheets::{read_grid, write_grid};
use novo_workflow::generate::{
    Generated, Mode, SheetProblem, SpecSheet, generate, macros_used, preview, spec_from_project,
};
use novo_workflow::options::{
    self, Assignment, Clause, Configuration, Difference, Finding, OptionDef, clauses_of,
    condition_from_clauses, condition_of, tests_for,
};
use novo_workflow::parametric::ParamKind;

use super::pdf::write_replacing;
use super::sheets::{hash, ours_or_free};
use super::{Level, NovoApp};

/// What kind of option the add form makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum NewKind {
    #[default]
    YesNo,
    Choice,
    Number,
}

/// The add-option form.
#[derive(Debug, Clone, Default)]
struct NewOption {
    id: String,
    label: String,
    kind: NewKind,
    /// Choices, comma separated.
    choices: String,
    min: f64,
    max: f64,
    default_number: f64,
}

/// The Project options window while it is open.
#[derive(Debug, Default)]
pub(crate) struct OptionsWindow {
    new: NewOption,
    variant_name: String,
    /// The variant the current choice is compared with; empty for none.
    compare: String,
    /// The expression text boxes under Advanced, with what each was last
    /// filled from (so an outside change, like Tie, shows up in them).
    page_raw: ConditionText,
    device_raw: ConditionText,
    error: Option<String>,
    /// What the window shows, kept until the project or the choice changes.
    shown: Option<Shown>,
}

#[derive(Debug, Default)]
struct ConditionText {
    text: String,
    synced: Option<(String, Option<String>)>,
    /// Why the picker could not write the last line, until a line is written.
    error: Option<String>,
}

/// A number being dragged: it is shown at once but written to the project
/// only when the drag (or the typed entry) ends, so one drag is one undo step.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(super) struct NumberDraft(Option<f64>);

impl NumberDraft {
    /// `changed`: the box reported a new value; `finished`: the drag or the
    /// entry ended. Returns the value to write, once.
    pub(super) fn feed(&mut self, value: f64, changed: bool, finished: bool) -> Option<f64> {
        if changed {
            self.0 = Some(value);
        }
        if finished { self.0.take() } else { None }
    }
}

#[derive(Debug)]
struct Shown {
    revision: u64,
    compare: String,
    configuration: Configuration,
    difference: Option<Difference>,
    findings: Vec<Finding>,
    /// Heat inside the cabinets with the current choice, and with the
    /// variant it is compared with.
    heat: Option<CabinetHeat>,
    heat_other: Option<CabinetHeat>,
}

/// The sum of the device losses inside the cabinets of one choice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct CabinetHeat {
    /// Watts at the load factors the parts and devices carry.
    pub watts: f64,
    /// Cabinet devices with no loss figure (counted as 0 W).
    pub without_figure: usize,
    /// Devices whose figure no second reader has checked.
    pub unconfirmed: usize,
}

/// Heat inside the cabinets when the machine is built as `assignment`: the
/// sum of the losses the parts carry (`power_loss_w`), as the Cabinet
/// sizing reads them. A model of the heat the devices put in, not of the
/// temperature; the Heat view does that.
pub(super) fn cabinet_heat(project: &Project, assignment: &Assignment) -> Option<CabinetHeat> {
    let made = options::variant_project(project, assignment).ok()?;
    let (mut watts, mut without_figure, mut unconfirmed) = (0.0, 0, 0);
    for structure in made.structures().filter(|s| s.enclosure) {
        let devices = novo_layout::sizing_model::sizing_devices(&made, structure.id);
        watts += novo_layout::sizing::total_loss(&devices);
        without_figure += devices.iter().filter(|d| d.power_loss <= 0.0).count();
        let off = novo_layout::model::off_plate_devices(&made, structure.id);
        unconfirmed += novo_layout::model::belonging(&made, structure.id)
            .into_iter()
            .filter(|d| !off.contains(&d.id.raw()) && novo_parts::loss_unconfirmed(&made, d))
            .count();
    }
    Some(CabinetHeat {
        watts,
        without_figure,
        unconfirmed,
    })
}

/// The Generate window while it is open.
#[derive(Default)]
pub(crate) struct GenerateWindow {
    path: Option<PathBuf>,
    sheet: Option<SpecSheet>,
    macros: BTreeMap<String, novo_core::BlockDefinition>,
    pub(super) missing: Vec<String>,
    mode: Mode,
    result: Option<Result<Generated, Vec<SheetProblem>>>,
    /// Project revision and mode the result was worked out for.
    result_for: Option<(u64, Mode, Assignment)>,
    error: Option<String>,
}

impl GenerateWindow {
    #[cfg(test)]
    pub(super) fn sheet_for_test(&self) -> Option<&SpecSheet> {
        self.sheet.as_ref()
    }

    #[cfg(test)]
    pub(super) fn macros_for_test(&self) -> &BTreeMap<String, novo_core::BlockDefinition> {
        &self.macros
    }
}

fn value_text(v: &Value) -> String {
    v.to_string()
}

impl NovoApp {
    pub(super) fn open_options(&mut self) {
        if self.backend.document().is_some() {
            self.wb.sheet_windows.options = Some(OptionsWindow::default());
        }
    }

    pub(super) fn open_generate(&mut self) {
        if self.backend.document().is_some() {
            self.wb.sheet_windows.generate = Some(GenerateWindow::default());
        }
    }

    /// `variant <name>`: makes a saved variant the current choice.
    pub(super) fn switch_variant(&mut self, name: Option<&str>) {
        let Some(name) = name.map(str::trim).filter(|n| !n.is_empty()) else {
            self.open_options();
            return;
        };
        self.edit_project("Switch variant", |tx| options::apply_variant(tx, name));
    }

    /// One undo step; a refusal is shown as a message.
    pub(super) fn edit_project(
        &mut self,
        label: &str,
        edit: impl FnOnce(&mut novo_core::Tx<'_>) -> novo_core::Result<()>,
    ) -> bool {
        let Some(doc) = self.backend.document_mut() else {
            return false;
        };
        match doc.transact(label, edit) {
            Ok(((), changes)) => {
                self.changed_outside_canvas(&changes);
                true
            }
            Err(e) => {
                self.message(Level::Error, format!("{label}: {e}"));
                self.learn_refused_running();
                false
            }
        }
    }

    // ----- project options -----------------------------------------------

    pub(super) fn options_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.sheet_windows.options.take() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project().clone()) else {
            return;
        };
        let current = options::current(&project);
        let defs = options::options(&project);
        let variants = options::variants(&project);
        let page = self.current_page;
        let selected_device = super::inspector::selected_device(&project, &self.selection());

        if win
            .shown
            .as_ref()
            .is_none_or(|s| s.revision != project.revision() || s.compare != win.compare)
        {
            let difference = (!win.compare.is_empty())
                .then(|| options::variant_assignment(&project, &win.compare).ok())
                .flatten()
                .map(|other| options::diff(&project, &other, &current));
            win.shown = Some(Shown {
                revision: project.revision(),
                compare: win.compare.clone(),
                configuration: options::configuration(&project, &current),
                difference,
                findings: options::lint(&project),
                heat: cabinet_heat(&project, &current),
                heat_other: (!win.compare.is_empty())
                    .then(|| options::variant_assignment(&project, &win.compare).ok())
                    .flatten()
                    .and_then(|other| cabinet_heat(&project, &other)),
            });
        }
        let mut set: Vec<(String, Value)> = Vec::new();
        let mut remove: Option<String> = None;
        let mut define: Option<OptionDef> = None;
        let mut save_variant = false;
        // Where the name box and the save button are, for the lesson card.
        let mut variant_rects: Option<(egui::Rect, egui::Rect)> = None;
        let mut tie_first: Option<egui::Rect> = None;
        let mut apply: Option<String> = None;
        let mut delete: Option<String> = None;
        let mut page_condition: Option<Option<String>> = None;
        let mut device_condition: Option<Option<String>> = None;
        let mut export_variant = false;
        let mut tie: Option<(OptionDef, Value)> = None;
        let mut untie = false;
        let targets = self.tie_targets();
        let nothing_selected = self.selection().is_empty();
        let tie_words = self.targets_words(&targets);
        let tie_words = if nothing_selected && !tie_words.is_empty() {
            format!("Nothing is selected, so this acts on {tie_words}")
        } else {
            tie_words
        };
        let tie_state = targets
            .first()
            .and_then(|t| options::describe_condition(&project, *t))
            .unwrap_or_else(|| "always appears".to_owned());
        let mut open = true;

        super::panel::dialog(ctx, "Project options and variants", [560.0, 640.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Options say what this machine can have. Pages and devices tied to an option \
appear in the documents only when it is on. The working project, the Schematic and the Cabinet \
always show everything.",
                );
                egui::ScrollArea::vertical().show(ui, |ui| {
                    novo_theme::widgets::section_label(ui, "Options");
                    if defs.is_empty() {
                        ui.add_space(4.0);
                        ui.label("No options yet. Add one below, for example Conveyor.");
                    }
                    for def in &defs {
                        ui.horizontal(|ui| {
                            ui.label(def.label());
                            let mut value = current
                                .get(&def.id)
                                .cloned()
                                .unwrap_or_else(|| def.default.clone());
                            if option_editor(ui, def, &mut value)
                                && current.get(&def.id) != Some(&value)
                            {
                                set.push((def.id.clone(), value));
                            }
                            ui.weak(format!("opt.{}", def.id));
                            if ui.small_button("Remove").clicked() {
                                remove = Some(def.id.clone());
                            }
                        });
                    }
                    ui.add_space(4.0);
                    ui.collapsing("Add an option", |ui| {
                        add_option_form(ui, &mut win.new, &mut define, &mut win.error);
                    });
                    if let Some(error) = &win.error {
                        novo_theme::widgets::banner(
                            ui,
                            novo_theme::widgets::Level::Error,
                            error,
                            |_| {},
                        );
                    }

                    ui.separator();
                    novo_theme::widgets::section_label(ui, "Variants");
                    ui.weak("A saved set of choices: Standard, With conveyor, Export 480 V.");
                    for v in &variants {
                        ui.horizontal(|ui| {
                            let is_current =
                                options::complete(&project, &v.values).is_ok_and(|a| a == current);
                            ui.label(&v.name);
                            if is_current {
                                ui.weak("current");
                            } else if ui.small_button("Apply").clicked() {
                                apply = Some(v.name.clone());
                            }
                            if ui
                                .selectable_label(win.compare == v.name, "Compare")
                                .on_hover_text(
                                    "What the current choice adds to or takes from this one",
                                )
                                .clicked()
                            {
                                win.compare = if win.compare == v.name {
                                    String::new()
                                } else {
                                    v.name.clone()
                                };
                            }
                            if ui.small_button("Delete").clicked() {
                                delete = Some(v.name.clone());
                            }
                        });
                    }
                    ui.horizontal(|ui| {
                        let name_box = ui.add(
                            egui::TextEdit::singleline(&mut win.variant_name)
                                .hint_text("Name of this choice")
                                .desired_width(180.0),
                        );
                        let save = ui.add_enabled(
                            !win.variant_name.trim().is_empty() && !defs.is_empty(),
                            egui::Button::new(save_variant_label(
                                options::variants(&project).iter().map(|v| v.name.as_str()),
                                &win.variant_name,
                            )),
                        );
                        variant_rects = Some((name_box.rect, save.rect));
                        if save.clicked() {
                            save_variant = true;
                        }
                    });

                    ui.separator();
                    novo_theme::widgets::section_label(ui, "Conditions");
                    ui.weak(
                        "Appears when ... Pick the options a page or device needs. \
No rule means it always appears.",
                    );
                    ui.strong("Current page");
                    if let Some(page) = page {
                        let current = condition_of(&project, page);
                        if let Some(change) = condition_editor(
                            ui,
                            &format!("page-{page:?}"),
                            &defs,
                            current,
                            &mut win.page_raw,
                        ) {
                            page_condition = Some(change);
                        }
                    } else {
                        ui.weak("Open a page to give it a condition.");
                    }
                    if let Some(device) = selected_device {
                        let tag = project
                            .device(device)
                            .map(|d| d.tag.to_string())
                            .unwrap_or_default();
                        ui.strong(format!("Selected {tag}"));
                        let current = condition_of(&project, device);
                        if let Some(change) = condition_editor(
                            ui,
                            &format!("device-{device:?}"),
                            &defs,
                            current,
                            &mut win.device_raw,
                        ) {
                            device_condition = Some(change);
                        }
                    } else {
                        ui.weak("Select a device on the drawing to give it a condition too.");
                    }

                    ui.add_space(6.0);
                    ui.strong("Tie the selection");
                    ui.weak(format!(
                        "{} now: {}. Pick the answer the selection needs; the selected \
devices and wires (or the page, when nothing is selected) then appear only with it.",
                        tie_words, tie_state
                    ));
                    ui.horizontal_wrapped(|ui| {
                        let mut first = true;
                        for def in &defs {
                            for (label, value) in tie_choices(def) {
                                let button = ui
                                    .small_button(label)
                                    .on_hover_text(format!("Only while {} is this", def.label()));
                                if first {
                                    first = false;
                                    tie_first = Some(button.rect);
                                    if crate::app::panel_dock::first_pass_of_step_in(
                                        ui.ctx(),
                                        crate::app::learn::focus::OPTIONS,
                                    ) {
                                        ui.scroll_to_rect(button.rect, Some(egui::Align::Center));
                                    }
                                }
                                if button.clicked() {
                                    tie = Some((def.clone(), value));
                                }
                            }
                        }
                        if ui
                            .small_button("Always")
                            .on_hover_text("Remove the condition: it appears in every variant")
                            .clicked()
                        {
                            untie = true;
                        }
                    });

                    if let Some(shown) = &win.shown {
                        ui.separator();
                        configuration_section(ui, shown, &win.compare);
                        if !shown.findings.is_empty() {
                            ui.separator();
                            novo_theme::widgets::section_label(ui, "Check");
                            for f in &shown.findings {
                                novo_theme::widgets::banner(
                                    ui,
                                    novo_theme::widgets::Level::Warning,
                                    &finding_text(&project, f),
                                    |_| {},
                                );
                            }
                        }
                    }

                    ui.separator();
                    if novo_theme::widgets::primary_button(ui, "Export PDF of the current choice")
                        .on_hover_text("The documents of this variant; the project is not changed")
                        .clicked()
                    {
                        export_variant = true;
                    }
                });
            });

        let mut touched = false;
        for (id, value) in set {
            touched = true;
            self.edit_project("Project option", |tx| options::set_option(tx, &id, value));
        }
        if let Some(id) = remove {
            touched = true;
            self.edit_project("Remove option", |tx| options::remove_option(tx, &id));
        }
        if let Some(def) = define {
            touched = true;
            let id = def.id.clone();
            // Defining an id again replaces the option; this form only adds.
            if let Some(taken) = defs.iter().find(|o| o.id == id) {
                win.error = Some(taken_message(taken));
            } else if self.edit_project("Add option", |tx| options::define_option(tx, def)) {
                win.error = None;
                win.new = NewOption::default();
            } else {
                win.error = Some(format!(
                    "Could not add '{id}'. Use lowercase letters, digits and _."
                ));
            }
        }
        if let Some(rect) = tie_first {
            self.anchor("options.tie_first", rect, "the first value");
        }
        if let Some((name_rect, save_rect)) = variant_rects {
            self.anchor("variants.name", name_rect, "Name of this choice");
            self.anchor_clicked(
                "variants.save",
                save_rect,
                "Save current choice as a variant",
                save_variant,
            );
        }
        if save_variant {
            let name = win.variant_name.trim().to_owned();
            if self.edit_project("Save variant", |tx| options::save_variant(tx, &name, "")) {
                win.variant_name.clear();
            }
        }
        if let Some(name) = apply {
            touched = true;
            self.edit_project("Switch variant", |tx| options::apply_variant(tx, &name));
        }
        if let Some(name) = delete {
            if win.compare == name {
                win.compare.clear();
            }
            self.edit_project("Delete variant", |tx| options::delete_variant(tx, &name));
        }
        if let (Some(change), Some(page)) = (page_condition, page) {
            let result = self.edit_project("Page condition", |tx| {
                options::set_condition(tx, page, change.as_deref())
            });
            if !result {
                win.error = Some("That condition is not valid".into());
            }
        }
        if let (Some(change), Some(device)) = (device_condition, selected_device) {
            self.edit_project("Device condition", |tx| {
                options::set_condition(tx, device, change.as_deref())
            });
        }
        if let Some((def, value)) = tie {
            self.tie_selection(&def, &value);
        }
        if untie {
            self.untie_command();
        }
        if export_variant {
            self.learn_command("export.variant_pdf");
            self.export_variant_pdf(None);
        }
        let _ = touched;
        if open {
            self.wb.sheet_windows.options = Some(win);
        }
    }

    /// `export variant <name>`: the PDF of one variant (the current choice
    /// when no name is given), next to the project, as `<name> <variant>.pdf`.
    pub(super) fn export_variant_pdf(&mut self, variant: Option<&str>) -> Option<PathBuf> {
        let (dir, stem) = self.export_base()?;
        let label = variant
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .unwrap_or("current")
            .to_owned();
        let path = ours_or_free(
            &dir,
            &format!("{stem} {label}"),
            "pdf",
            &self.wb.exports.sheets,
        );
        self.export_variant_pdf_to(&path, variant)
    }

    /// Writes the PDF of a variant to `path`.
    pub fn export_variant_pdf_to(
        &mut self,
        path: &std::path::Path,
        variant: Option<&str>,
    ) -> Option<PathBuf> {
        let project = self.backend.document()?.project().clone();
        let (assignment, label) = match variant.map(str::trim).filter(|v| !v.is_empty()) {
            Some(name) => match options::variant_assignment(&project, name) {
                Ok(a) => (a, name.to_owned()),
                Err(e) => {
                    self.message(Level::Error, format!("Export variant: {e}"));
                    return None;
                }
            },
            None => (options::current(&project), "current".to_owned()),
        };
        let made = match options::machine_project(&project, &assignment) {
            Ok(p) => p,
            Err(e) => {
                self.message(Level::Error, format!("Export variant: {e}"));
                return None;
            }
        };
        let options = novo_pdf::PdfOptions::default();
        let art = self
            .library()
            .map(|lib| novo_editor::art::LibraryArt::new(lib, options.style.symbol));
        let result = match &art {
            Some(art) => novo_pdf::export_pdf_with_art(&made, &options, art),
            None => {
                novo_pdf::export_pdf_with_art(&made, &options, &novo_canvas::model::PlaceholderArt)
            }
        }
        .map_err(|e| e.to_string())
        .and_then(|bytes| {
            write_replacing(path, &bytes).map_err(|e| e.to_string())?;
            Ok(hash(&bytes))
        });
        match result {
            Ok(h) => {
                self.wb.exports.sheets.insert(path.to_owned(), h);
                self.message_file(
                    // No page count: long lists and the checks add sheets.
                    format!("Exported the {label} variant to {}", path.display()),
                    path,
                );
                self.wb.exports.last = Some(path.to_owned());
                Some(path.to_owned())
            }
            Err(e) => {
                self.job_fail(
                    "export.variant_pdf",
                    "Variant PDF failed",
                    Level::Error,
                    format!("Could not export the PDF: {e}"),
                );
                None
            }
        }
    }

    // ----- spec sheet ----------------------------------------------------

    /// Writes the spec sheet of the project's placed macros as `.xlsx`.
    pub(super) fn export_spec(&mut self) -> Option<PathBuf> {
        let (dir, stem) = self.export_base()?;
        let path = ours_or_free(
            &dir,
            &format!("{stem} spec"),
            "xlsx",
            &self.wb.exports.sheets,
        );
        self.export_spec_to(&path)
    }

    pub fn export_spec_to(&mut self, path: &std::path::Path) -> Option<PathBuf> {
        let sheet = spec_from_project(self.backend.document()?.project());
        if sheet.rows.is_empty() {
            self.message(
                Level::Info,
                "Nothing to export: no macros are placed in this project yet",
            );
            return None;
        }
        let mut rows = vec![sheet.headers.clone()];
        rows.extend(sheet.rows.iter().cloned());
        let bytes = match write_grid(&rows) {
            Ok(b) => b,
            Err(e) => {
                self.job_fail(
                    "export.spec",
                    "Spec sheet not written",
                    Level::Error,
                    format!("Could not write the spec sheet: {e}"),
                );
                return None;
            }
        };
        match write_replacing(path, &bytes) {
            Ok(()) => {
                self.wb.exports.sheets.insert(path.to_owned(), hash(&bytes));
                self.message_file(
                    format!("Exported {} rows to {}", sheet.rows.len(), path.display()),
                    path,
                );
                self.wb.exports.last = Some(path.to_owned());
                Some(path.to_owned())
            }
            Err(e) => {
                self.job_fail_at(
                    "export.spec",
                    "Spec sheet not written",
                    Level::Error,
                    format!("Could not write {}: {e}", path.display()),
                    path,
                );
                None
            }
        }
    }

    pub(super) fn generate_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.sheet_windows.generate.take() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project().clone()) else {
            return;
        };
        let assignment = options::current(&project);
        let mut pick = false;
        let mut run = false;
        let mut open = true;
        let has_problems = matches!(win.result, Some(Err(_)));

        super::panel::dialog(ctx, "Generate pages from a spec sheet", [560.0, 560.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                super::window_help::add(
                    ctx,
                    "One row per macro: Macro, Page, Structure, When, then a column for each macro \
parameter. Pages and tags are made fresh; nothing is generated if any row has a problem.",
                );
                ui.horizontal(|ui| {
                    if ui.button("Choose spec sheet (.xlsx or .csv)").clicked() {
                        pick = true;
                    }
                    match &win.path {
                        Some(p) => ui.label(p.display().to_string()),
                        None => ui.weak("no file chosen"),
                    };
                });
                if let Some(error) = &win.error {
                    novo_theme::widgets::banner(
                        ui,
                        novo_theme::widgets::Level::Error,
                        error,
                        |_| {},
                    );
                }
                if win.sheet.is_some() {
                    ui.horizontal(|ui| {
                        // Replace removes the pages and devices generated before, then generates again.
                        let mut at = usize::from(win.mode == Mode::Replace);
                        if novo_theme::widgets::segmented(
                            ui,
                            &mut at,
                            &["Add new pages", "Replace pages an earlier run made"],
                        ) {
                            win.mode = if at == 1 { Mode::Replace } else { Mode::Add };
                        }
                    });
                }
                for name in &win.missing {
                    novo_theme::widgets::banner(
                        ui,
                        novo_theme::widgets::Level::Warning,
                        &format!("Macro '{name}' is not in your library"),
                        |_| {},
                    );
                }
                ui.separator();
                // The pane scrolls the whole form, so Generate sits above the
                // preview: it stays in view however many rows the sheet has.
                let ready = matches!(&win.result, Some(Ok(g)) if !g.placements.is_empty());
                if ui
                    .add_enabled_ui(ready && !has_problems, |ui| {
                        novo_theme::widgets::primary_button(ui, "Generate")
                    })
                    .inner
                    .clicked()
                {
                    run = true;
                }
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(360.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| match &win.result {
                        None => {
                            ui.weak("Choose a spec sheet to see what it would make.");
                        }
                        Some(Err(problems)) => {
                            novo_theme::widgets::banner(
                                ui,
                                novo_theme::widgets::Level::Error,
                                &format!(
                                    "{} problem(s); nothing would be generated",
                                    problems.len()
                                ),
                                |_| {},
                            );
                            for p in problems {
                                ui.label(p.to_string());
                            }
                        }
                        Some(Ok(g)) => {
                            ui.strong(format!(
                                "{} placement(s) on {} page(s)",
                                g.placements.len(),
                                g.pages.len()
                            ));
                            if g.replaced_pages > 0 {
                                ui.weak(format!(
                                    "{} earlier page(s) would be replaced",
                                    g.replaced_pages
                                ));
                            }
                            if !g.skipped.is_empty() {
                                ui.weak(format!(
                                    "{} row(s) left out by their When condition",
                                    g.skipped.len()
                                ));
                            }
                            for w in &g.warnings {
                                novo_theme::widgets::banner(
                                    ui,
                                    novo_theme::widgets::Level::Warning,
                                    w,
                                    |_| {},
                                );
                            }
                            ui.add_space(4.0);
                            for p in &g.placements {
                                for report in &p.reports {
                                    let tags: Vec<String> =
                                        report.tags.iter().map(|t| t.to_string()).collect();
                                    ui.label(format!(
                                        "line {}: {}  {}",
                                        p.line,
                                        p.macro_name,
                                        tags.join(", ")
                                    ));
                                }
                            }
                        }
                    });
            });

        if pick {
            self.pick_spec(&mut win);
        }
        if let Some(sheet) = &win.sheet {
            let key = (project.revision(), win.mode, assignment.clone());
            if win.result_for.as_ref() != Some(&key) {
                let macros = &win.macros;
                let lookup = |name: &str| macros.get(&name.to_lowercase()).cloned();
                win.result = Some(preview(&project, sheet, &lookup, &assignment, win.mode));
                win.result_for = Some(key);
            }
        }
        if run && let Some(sheet) = win.sheet.clone() {
            let macros = win.macros.clone();
            let lookup = move |name: &str| macros.get(&name.to_lowercase()).cloned();
            let mode = win.mode;
            let mut outcome: Option<Result<Generated, Vec<SheetProblem>>> = None;
            let Some(doc) = self.backend.document_mut() else {
                return;
            };
            match doc.transact("Generate from spec sheet", |tx| {
                generate(tx, &sheet, &lookup, &assignment, mode)
            }) {
                Ok((result, changes)) => {
                    self.changed_outside_canvas(&changes);
                    outcome = Some(result);
                }
                Err(e) => win.error = Some(e.to_string()),
            }
            match outcome {
                Some(Ok(g)) => {
                    self.message(
                        Level::Info,
                        format!(
                            "Generated {} placement(s) on {} page(s)",
                            g.placements.len(),
                            g.pages.len()
                        ),
                    );
                    if let Some(first) = g.pages.first() {
                        self.show_page(*first);
                    }
                    return;
                }
                Some(Err(problems)) => win.result = Some(Err(problems)),
                None => {}
            }
        }
        if open {
            self.wb.sheet_windows.generate = Some(win);
        }
    }

    fn pick_spec(&mut self, win: &mut GenerateWindow) {
        let Some(path) = crate::dialogs::FileDialog::new()
            .add_filter("Spec sheet", &["xlsx", "csv"])
            .pick_file()
        else {
            return;
        };
        self.load_spec(win, path);
    }

    pub(super) fn load_spec(&mut self, win: &mut GenerateWindow, path: PathBuf) {
        win.error = None;
        win.result_for = None;
        let sheet = match path.extension().and_then(|e| e.to_str()) {
            Some(e) if e.eq_ignore_ascii_case("xlsx") => std::fs::read(&path)
                .map_err(|e| e.to_string())
                .and_then(|b| read_grid(&b).map_err(|e| e.to_string()))
                .map(|mut rows| SpecSheet {
                    headers: rows.remove(0),
                    rows,
                }),
            _ => std::fs::read(&path)
                .map_err(|e| e.to_string())
                .map(|b| SpecSheet::from_csv(&novo_interop::sheets::decode_csv(&b))),
        };
        match sheet {
            Ok(sheet) => {
                let (macros, missing) = load_macros(&macros_used(&sheet));
                win.macros = macros;
                win.missing = missing;
                win.sheet = Some(sheet);
                win.path = Some(path);
            }
            Err(e) => {
                win.error = Some(format!("Could not read {}: {e}", path.display()));
                win.sheet = None;
                win.result = None;
            }
        }
    }
}

/// The macros the sheet names, from the user's library and the starters
/// that ship with the app, keyed by lowercase name; and the names not found.
pub(crate) fn load_macros(
    names: &[String],
) -> (BTreeMap<String, novo_core::BlockDefinition>, Vec<String>) {
    use novo_parts::{MacroLibrary, starter_macros};
    let mut found: BTreeMap<String, novo_core::BlockDefinition> = BTreeMap::new();
    // Unit tests read only the shipped starters, so a macro in the developer's
    // own library cannot change what they expect.
    let user = if cfg!(test) {
        None
    } else {
        MacroLibrary::user()
    };
    if let Some(lib) = user {
        let (entries, _) = lib.list();
        for entry in entries {
            let key = entry.name.to_lowercase();
            if names.iter().any(|n| n.eq_ignore_ascii_case(&entry.name))
                && let Ok(mut def) = lib.definition_for_project(&entry.path)
            {
                // The installed copy of a shipped starter has the same typed and calculated
                // parameters as the shipped one (power, voltage, rated current).
                novo_workflow::parametric::enrich_starter(&mut def);
                found.insert(key, def);
            }
        }
    }
    for (_, file) in starter_macros() {
        let key = file.name.to_lowercase();
        if names.iter().any(|n| n.eq_ignore_ascii_case(&file.name)) {
            let mut def = file.definition;
            novo_workflow::parametric::enrich_starter(&mut def);
            found.entry(key).or_insert(def);
        }
    }
    let missing = names
        .iter()
        .filter(|n| !found.contains_key(&n.to_lowercase()))
        .cloned()
        .collect();
    (found, missing)
}

fn option_editor(ui: &mut egui::Ui, def: &OptionDef, value: &mut Value) -> bool {
    let before = value.clone();
    match def.spec.kind {
        ParamKind::Bool => {
            let mut on = matches!(value, Value::Bool(true));
            ui.checkbox(&mut on, "");
            *value = Value::Bool(on);
        }
        ParamKind::Choice => {
            let shown = value_text(value);
            let (labels, stale) = choice_labels(&def.spec.choices, &shown);
            let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
            let mut at = choice_position(&def.spec.choices, &shown);
            if !refs.is_empty()
                && novo_theme::kit::dropdown(ui, ("option", &def.id), &mut at, &refs)
                && let Some(c) = labels.get(at).filter(|_| !(stale && at == 0))
            {
                *value = def.check(&Value::Text(c.clone())).unwrap_or(before.clone());
            }
        }
        ParamKind::Number => {
            let mut n = match value {
                Value::Int(i) => *i as f64,
                Value::Float(f) => *f,
                _ => 0.0,
            };
            let mut field = novo_theme::kit::NumberField::new(&mut n).decimals(4);
            if let (Some(min), Some(max)) = (def.spec.min, def.spec.max) {
                field = field.range(min..=max);
            }
            ui.add(field);
            *value = novo_workflow::expr::Val::Num(n).to_value();
        }
        _ => {
            let mut text = value_text(value);
            ui.add(egui::TextEdit::singleline(&mut text).desired_width(140.0));
            *value = Value::Text(text);
        }
    }
    *value != before
}

/// The labels of a Choice dropdown. A stored value that is not one of the
/// choices comes first with a note, so it is shown instead of the first
/// choice; the flag says whether that extra entry is there.
fn choice_labels(choices: &[String], stored: &str) -> (Vec<String>, bool) {
    let mut labels = Vec::with_capacity(choices.len() + 1);
    let stale = !choices.is_empty() && !choices.iter().any(|c| c == stored);
    if stale {
        labels.push(format!("{stored} (not in the list)"));
    }
    labels.extend(choices.iter().cloned());
    (labels, stale)
}

/// The dropdown position of `stored`: its index in the choices, or 0 for a
/// stale value, which is the extra first entry.
fn choice_position(choices: &[String], stored: &str) -> usize {
    choices.iter().position(|c| c == stored).unwrap_or(0)
}

/// Saving under a name that is there already replaces it, so the button says so.
fn save_variant_label<'a>(mut names: impl Iterator<Item = &'a str>, typed: &str) -> String {
    match names.find(|n| n.eq_ignore_ascii_case(typed.trim())) {
        Some(name) => format!("Replace variant {name}"),
        None => "Save current choice as a variant".to_owned(),
    }
}

fn taken_message(taken: &OptionDef) -> String {
    format!(
        "'{}' is already used in conditions by {}. Type another id, or remove that option first.",
        taken.id,
        taken.label()
    )
}

fn add_option_form(
    ui: &mut egui::Ui,
    form: &mut NewOption,
    define: &mut Option<OptionDef>,
    error: &mut Option<String>,
) {
    ui.horizontal(|ui| {
        ui.label("Name");
        ui.add(
            egui::TextEdit::singleline(&mut form.label)
                .hint_text("Conveyor")
                .desired_width(140.0),
        );
        ui.label("Kind");
        novo_theme::kit::dropdown_of(
            ui,
            "new_option_kind",
            &mut form.kind,
            &[
                (NewKind::YesNo, "Yes or no"),
                (NewKind::Choice, "One of a list"),
                (NewKind::Number, "Number"),
            ],
        );
    });
    match form.kind {
        NewKind::Choice => {
            ui.horizontal(|ui| {
                ui.label("Choices");
                ui.add(
                    egui::TextEdit::singleline(&mut form.choices)
                        .hint_text("400V, 480V")
                        .desired_width(220.0),
                );
            });
        }
        NewKind::Number => {
            ui.horizontal(|ui| {
                ui.label("Min");
                ui.add(novo_theme::kit::NumberField::new(&mut form.min));
                ui.label("Max");
                ui.add(novo_theme::kit::NumberField::new(&mut form.max));
                ui.label("Default");
                ui.add(novo_theme::kit::NumberField::new(&mut form.default_number));
            });
        }
        NewKind::YesNo => {}
    }
    let id = if form.id.trim().is_empty() {
        slug(&form.label)
    } else {
        form.id.trim().to_owned()
    };
    ui.horizontal(|ui| {
        ui.label("Used in conditions as");
        ui.add(
            egui::TextEdit::singleline(&mut form.id)
                .hint_text(slug(&form.label))
                .desired_width(120.0),
        );
        if ui
            .add_enabled(!id.is_empty(), egui::Button::new("Add option"))
            .clicked()
        {
            let label = form.label.trim();
            let def = match form.kind {
                NewKind::YesNo => OptionDef::yes_no(&id, label, false),
                NewKind::Choice => {
                    let choices: Vec<String> = form
                        .choices
                        .split(',')
                        .map(|c| c.trim().to_owned())
                        .filter(|c| !c.is_empty())
                        .collect();
                    if choices.len() < 2 {
                        *error = Some("A list option needs at least two choices".into());
                        return;
                    }
                    let refs: Vec<&str> = choices.iter().map(String::as_str).collect();
                    OptionDef::choice(&id, label, &refs, refs[0])
                }
                NewKind::Number => {
                    if form.min > form.max || !(form.min..=form.max).contains(&form.default_number)
                    {
                        *error = Some("Min, max and the default do not fit together".into());
                        return;
                    }
                    OptionDef::number(&id, label, form.min, form.max, form.default_number)
                }
            };
            *error = None;
            *define = Some(def);
        }
    });
}

/// `Export 480 V` becomes `export_480_v`.
fn slug(label: &str) -> String {
    let out = novo_util::slug::slug_ascii(label, '_');
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        format!("o_{out}")
    } else {
        out
    }
}

fn configuration_section(ui: &mut egui::Ui, shown: &Shown, compare: &str) {
    let c = &shown.configuration;
    let pages_on = c.pages.iter().filter(|p| p.active).count();
    novo_theme::widgets::section_label(ui, "What the current choice includes");
    ui.label(format!(
        "{} of {} pages · {} devices ({} left out) · {} order numbers, {} parts",
        pages_on,
        c.pages.len(),
        c.devices.len(),
        c.devices_off.len(),
        c.bom.len(),
        c.bom.iter().map(|l| l.quantity).sum::<u32>(),
    ));
    if !c.unassigned.is_empty() {
        novo_theme::widgets::banner(
            ui,
            novo_theme::widgets::Level::Warning,
            &format!(
                "{} without a part: {}",
                c.unassigned.len(),
                c.unassigned.join(", ")
            ),
            |_| {},
        );
    }
    for (_, error) in &c.errors {
        novo_theme::widgets::banner(
            ui,
            novo_theme::widgets::Level::Warning,
            &format!("Condition: {error}"),
            |_| {},
        );
    }
    if let Some(h) = shown.heat {
        let mut text = format!(
            "Heat inside the cabinets: {:.0} W of device losses",
            h.watts
        );
        if let Some(other) = shown.heat_other {
            text.push_str(&format!(
                " ({:+.0} W against {compare})",
                h.watts - other.watts
            ));
        }
        ui.label(text).on_hover_text(
            "The sum of the loss figures of the parts in the cabinets, as the Cabinet sizing \
             reads them. It is what the devices put in, not a temperature: the Heat view \
             works that out.",
        );
        if h.unconfirmed > 0 {
            ui.weak(format!(
                "{} loss figures are not confirmed: no second reader has checked them",
                h.unconfirmed
            ));
        }
        if h.without_figure > 0 {
            ui.weak(format!(
                "{} cabinet devices have no loss figure and count as 0 W",
                h.without_figure
            ));
        }
    }
    ui.collapsing("Pages", |ui| {
        for p in &c.pages {
            let mark = if p.active { "●" } else { "○" };
            let text = format!("{mark} {} {}", p.name, p.title);
            if p.active {
                ui.label(text);
            } else {
                ui.weak(text);
            }
        }
    });
    if let Some(d) = &shown.difference {
        ui.add_space(4.0);
        ui.strong(format!("Compared with {compare}"));
        if d.is_empty() {
            ui.weak("No difference in pages, devices or parts");
        }
        for (key, items, sign) in [
            ("Pages added", &d.pages_added, "+"),
            ("Pages removed", &d.pages_removed, "−"),
            ("Devices added", &d.devices_added, "+"),
            ("Devices removed", &d.devices_removed, "−"),
        ] {
            if !items.is_empty() {
                ui.label(format!("{key}: {sign} {}", items.join(", ")));
            }
        }
        for ((maker, order), before, after) in &d.bom_changes {
            ui.label(format!("{maker} {order}: {before} → {after}"));
        }
    }
}

/// The answers an object can be tied to: both answers of a yes/no option
/// and every choice; a number is typed as a condition.
fn tie_choices(def: &OptionDef) -> Vec<(String, Value)> {
    match def.spec.kind {
        ParamKind::Bool => vec![
            (def.label().to_owned(), Value::Bool(true)),
            (format!("no {}", def.label()), Value::Bool(false)),
        ],
        ParamKind::Choice => def
            .spec
            .choices
            .iter()
            .map(|c| (format!("{} {c}", def.label()), Value::Text(c.clone())))
            .collect(),
        _ => Vec::new(),
    }
}

/// The rule of one page or device as lines to pick: option, is / is not,
/// value. Returns the new condition when a line was changed (`Some(None)`
/// removes it). A condition typed by hand that the lines cannot say stays as
/// text under Advanced, where it can also be edited.
fn condition_editor(
    ui: &mut egui::Ui,
    key: &str,
    defs: &[OptionDef],
    current: Option<String>,
    raw: &mut ConditionText,
) -> Option<Option<String>> {
    let mut result = None;
    let lines = match current.as_deref() {
        None => Some(Vec::new()),
        Some(c) if c.trim().is_empty() => Some(Vec::new()),
        Some(c) => clauses_of(defs, c),
    };
    match lines {
        None => {
            ui.horizontal_wrapped(|ui| {
                ui.weak(format!(
                    "Written as an expression: {}.",
                    current.as_deref().unwrap_or_default()
                ));
                if ui
                    .small_button("Remove this expression")
                    .on_hover_text(
                        "Clears the rule so it can be picked line by line. Undo brings it back",
                    )
                    .clicked()
                {
                    result = Some(None);
                }
            });
        }
        Some(_) if defs.is_empty() => {
            ui.weak("Add an option above first, then a rule can use it.");
        }
        Some(mut lines) => {
            let mut changed = false;
            let mut remove = None;
            let taken: Vec<String> = lines.iter().map(|l| l.option.clone()).collect();
            if lines.is_empty() {
                ui.weak("Always appears. No rule yet.");
            }
            for (i, line) in lines.iter_mut().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    let def = defs
                        .iter()
                        .find(|d| d.id == line.option)
                        .unwrap_or(&defs[0]);
                    let mut chosen = def.id.clone();
                    {
                        // One line per option: the others are taken.
                        let open: Vec<&OptionDef> = defs
                            .iter()
                            .filter(|d| d.id == def.id || !taken.contains(&d.id))
                            .collect();
                        let labels: Vec<&str> = open.iter().map(|d| d.label()).collect();
                        let mut at = open.iter().position(|d| d.id == def.id).unwrap_or(0);
                        if novo_theme::kit::dropdown(ui, (key, i, "option"), &mut at, &labels) {
                            chosen = open[at].id.clone();
                        }
                    }
                    let mut def = def;
                    if let Some(d) = defs.iter().find(|d| d.id == chosen && d.id != def.id) {
                        def = d;
                        *line = Clause::first_for(d);
                        changed = true;
                    }
                    let tests = tests_for(def);
                    if tests.len() > 1 {
                        let choices: Vec<_> = tests.iter().map(|t| (*t, t.words())).collect();
                        changed |= novo_theme::kit::dropdown_of(
                            ui,
                            (key, i, "test"),
                            &mut line.test,
                            &choices,
                        );
                    } else {
                        ui.label(line.test.words());
                    }
                    match def.spec.kind {
                        ParamKind::Bool => {
                            let mut yes = line.value == Value::Bool(true);
                            changed |= novo_theme::kit::dropdown_of(
                                ui,
                                (key, i, "value"),
                                &mut yes,
                                &[(true, "yes"), (false, "no")],
                            );
                            line.value = Value::Bool(yes);
                        }
                        ParamKind::Choice => {
                            let mut text = match &line.value {
                                Value::Text(t) => t.clone(),
                                _ => String::new(),
                            };
                            let (labels, stale) = choice_labels(&def.spec.choices, &text);
                            let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
                            let mut at = choice_position(&def.spec.choices, &text);
                            if !refs.is_empty()
                                && novo_theme::kit::dropdown(ui, (key, i, "value"), &mut at, &refs)
                                && let Some(c) = labels.get(at).filter(|_| !(stale && at == 0))
                            {
                                text = c.clone();
                                changed = true;
                            }
                            line.value = Value::Text(text);
                        }
                        _ => {
                            let draft_id = egui::Id::new((key, i, "draft"));
                            let mut draft: NumberDraft =
                                ui.data(|d| d.get_temp(draft_id)).unwrap_or_default();
                            let mut n = draft.0.unwrap_or(match &line.value {
                                Value::Int(i) => *i as f64,
                                Value::Float(f) => *f,
                                _ => 0.0,
                            });
                            let mut field = novo_theme::kit::NumberField::new(&mut n)
                                .step(0.1)
                                .decimals(4);
                            if let (Some(lo), Some(hi)) = (def.spec.min, def.spec.max) {
                                field = field.range(lo..=hi);
                            }
                            let response = ui.add(field);
                            let finished = response.drag_stopped() || response.lost_focus();
                            if let Some(done) = draft.feed(n, response.changed(), finished) {
                                line.value = novo_workflow::expr::Val::Num(done).to_value();
                                changed = true;
                            }
                            ui.data_mut(|d| d.insert_temp(draft_id, draft));
                        }
                    }
                    if ui
                        .small_button(novo_theme::icons::X)
                        .on_hover_text("Remove this line")
                        .clicked()
                    {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                lines.remove(i);
                changed = true;
            }
            let free = defs
                .iter()
                .find(|d| !lines.iter().any(|l| l.option == d.id));
            let add = ui
                .add_enabled(free.is_some(), egui::Button::new("+ Add a rule").small())
                .on_hover_text("All the lines must hold for it to appear, one line per option")
                .clicked();
            if let (true, Some(def)) = (add, free) {
                lines.push(Clause::first_for(def));
                changed = true;
            }
            if changed {
                match condition_from_clauses(defs, &lines) {
                    Ok(condition) => {
                        raw.error = None;
                        result = Some(condition);
                    }
                    Err(e) => raw.error = Some(e.to_string()),
                }
            }
            if let Some(error) = &raw.error {
                novo_theme::widgets::banner(ui, novo_theme::widgets::Level::Error, error, |_| {});
            }
        }
    }

    let sync = (key.to_owned(), current.clone());
    if raw.synced.as_ref() != Some(&sync) {
        raw.text = current.unwrap_or_default();
        raw.synced = Some(sync);
    }
    egui::CollapsingHeader::new("Advanced: type the expression")
        .id_salt((key, "advanced"))
        .show(ui, |ui| {
            ui.weak(
                "For example opt.conveyor || opt.compact, or opt.supply == '480V' && !opt.compact.",
            );
            ui.horizontal(|ui| {
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut raw.text)
                        .hint_text("always")
                        .desired_width(260.0),
                );
                let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button("Set").clicked() || enter {
                    let c = raw.text.trim();
                    result = Some((!c.is_empty()).then(|| c.to_owned()));
                }
            });
        });
    result
}

fn finding_text(project: &Project, f: &Finding) -> String {
    let name = |id: AnyId| match id {
        AnyId::Page(p) => project
            .page(p)
            .map(|p| format!("page {}", p.name))
            .unwrap_or_default(),
        AnyId::Device(d) => project
            .device(d)
            .map(|d| d.tag.to_string())
            .unwrap_or_default(),
        other => format!("{other:?}"),
    };
    match f {
        Finding::BadCondition { object, error } => {
            format!(
                "Condition on {} cannot be evaluated: {error}",
                name(*object)
            )
        }
        Finding::UnusedOption(id) => format!("Option '{id}' is not used by any condition or macro"),
        Finding::UnknownInVariant { variant, option } => {
            format!("Variant '{variant}' sets '{option}', which is not an option")
        }
    }
}

#[cfg(test)]
mod suite_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_choice_outside_the_list_is_shown_first_and_not_replaced() {
        let choices = vec!["400V".to_owned(), "480V".to_owned()];
        let (labels, stale) = choice_labels(&choices, "230V");
        assert!(stale);
        assert_eq!(labels[0], "230V (not in the list)");
        assert_eq!(labels.len(), 3);
        assert_eq!(choice_position(&choices, "230V"), 0);
        let (labels, stale) = choice_labels(&choices, "480V");
        assert!(!stale);
        assert_eq!(labels, choices);
        assert_eq!(choice_position(&choices, "480V"), 1);
    }

    #[test]
    fn a_drag_writes_once_when_it_ends() {
        let mut draft = NumberDraft::default();
        for frame in 1..=30 {
            assert_eq!(draft.feed(f64::from(frame), true, false), None);
        }
        assert_eq!(draft.feed(30.0, false, true), Some(30.0));
        // A click that changed nothing writes nothing, and the draft is gone.
        assert_eq!(draft.feed(30.0, false, true), None);
        // A typed entry changes and ends in the same frame.
        assert_eq!(draft.feed(5.0, true, true), Some(5.0));
    }

    #[test]
    fn an_existing_variant_name_says_replace() {
        let names = ["Export 480 V"];
        let label = |typed| save_variant_label(names.iter().copied(), typed);
        assert_eq!(label("export 480 v "), "Replace variant Export 480 V");
        assert_eq!(label("Other"), "Save current choice as a variant");
    }

    #[test]
    fn a_taken_id_names_the_option_that_has_it() {
        let taken = OptionDef::yes_no("pump", "Pump", false);
        let message = taken_message(&taken);
        assert!(message.starts_with("'pump' is already used in conditions by Pump."));
    }

    #[test]
    fn labels_become_ids() {
        assert_eq!(slug("Conveyor"), "conveyor");
        assert_eq!(slug("Export 480 V"), "export_480_v");
        assert_eq!(slug("480V supply"), "o_480v_supply");
        assert_eq!(slug("  "), "");
    }

    #[test]
    fn starter_macros_are_found_without_a_library_file() {
        let (found, missing) = load_macros(&["Motor starter".to_string(), "nope".to_string()]);
        assert!(missing.contains(&"nope".to_string()));
        // Starters ship in the app, so a sheet works on a fresh install.
        assert!(found.len() <= 1);
    }
}
