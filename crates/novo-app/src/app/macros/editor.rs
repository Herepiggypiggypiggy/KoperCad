//! The macro editor: define, change and remove the parameters of a macro in
//! the library (`macro.edit`, Ctrl+K "edit macro", or the
//! "Edit parameters..." button of the macro browser).
//!
//! A parameter has a name, a type and a default. Texts and device properties
//! of the macro name it as `{name}`; the Place macro window then asks for it
//! with the default filled in. Saving writes the library file again, which
//! raises its revision, so projects holding an older copy are offered the
//! update (Macros > "Newer in the library"). The engine is
//! `novo_parts::{ParamDraft, validate_parameters, MacroLibrary::set_parameters}`.
//! Company macros are read-only here; copy one to your own library first.

use eframe::egui;
use novo_parts::{MacroLibrary, ParamDraft, ParamKind, param_drafts, validate_parameters};

use crate::app::{Level, NovoApp};

/// The narrowest the editor can be and still show a parameter on one line.
const WIDE_GRID: f32 = 560.0;

/// State of the macro editor window.
#[derive(Default)]
pub(crate) struct MacroEditor {
    pub(in crate::app) open: bool,
    /// Library path of the macro being edited.
    pub(in crate::app) path: Option<String>,
    pub(in crate::app) name: String,
    pub(in crate::app) drafts: Vec<ParamDraft>,
    /// What the macro had when loaded, to tell whether anything changed.
    loaded: Vec<ParamDraft>,
    /// The company library is shown: nothing can be saved.
    pub(in crate::app) read_only: bool,
    pub(in crate::app) error: Option<String>,
    /// `{name}` references no parameter answers (warning, not an error).
    pub(in crate::app) dangling: Vec<String>,
    pub(in crate::app) status: String,
}

impl MacroEditor {
    /// Loads the parameters of the macro at `path`.
    pub(in crate::app) fn load(&mut self, library: &MacroLibrary, path: &str, read_only: bool) {
        self.read_only = read_only;
        self.error = None;
        self.status.clear();
        match library.load(path) {
            Ok(file) => {
                self.path = Some(path.to_owned());
                self.name = file.name.clone();
                self.drafts = param_drafts(&file.definition.parameters);
                self.loaded = self.drafts.clone();
                self.refresh_dangling(library);
            }
            Err(e) => {
                self.path = None;
                self.name.clear();
                self.drafts.clear();
                self.loaded.clear();
                self.dangling.clear();
                self.error = Some(format!("Could not read the macro: {e}"));
            }
        }
    }

    pub(in crate::app) fn changed(&self) -> bool {
        self.drafts != self.loaded
    }

    pub(in crate::app) fn add(&mut self) {
        let mut n = self.drafts.len() + 1;
        let name = loop {
            let candidate = format!("param{n}");
            if self.drafts.iter().all(|d| d.name != candidate) {
                break candidate;
            }
            n += 1;
        };
        self.drafts.push(ParamDraft {
            name,
            ..ParamDraft::new()
        });
    }

    pub(in crate::app) fn remove(&mut self, index: usize) {
        if index < self.drafts.len() {
            self.drafts.remove(index);
        }
    }

    /// References in the macro's texts that the current list does not answer.
    fn refresh_dangling(&mut self, library: &MacroLibrary) {
        self.dangling.clear();
        let (Some(path), Ok(list)) = (&self.path, validate_parameters(&self.drafts)) else {
            return;
        };
        if let Ok(file) = library.load(path) {
            self.dangling = file.unknown_references(&list);
        }
    }

    /// Checks and writes the list. Returns whether it was saved.
    pub(in crate::app) fn save(&mut self, library: &MacroLibrary) -> bool {
        if self.read_only {
            self.error = Some("Company macros are read-only. Copy it to your macros first.".into());
            return false;
        }
        let Some(path) = self.path.clone() else {
            return false;
        };
        let list = match validate_parameters(&self.drafts) {
            Ok(list) => list,
            Err(reason) => {
                self.error = Some(reason);
                return false;
            }
        };
        match library.set_parameters(&path, list) {
            Ok(()) => {
                self.error = None;
                self.status = format!("Saved {} parameter(s) in {}", self.drafts.len(), self.name);
                self.loaded = self.drafts.clone();
                self.refresh_dangling(library);
                true
            }
            Err(e) => {
                self.error = Some(format!("Could not save: {e}"));
                false
            }
        }
    }
}

impl NovoApp {
    /// `macro.edit`: opens the editor on the macro named by `argument`, else
    /// on the one selected in the browser, else on the first in the library.
    pub(in crate::app) fn open_macro_editor(&mut self, argument: Option<&str>) {
        self.wb.macro_windows.browser.show();
        let b = &self.wb.macro_windows.browser;
        let Some(lib) = b.library.clone() else {
            self.refuse_tool(Level::Warning, "No macro library on this machine");
            return;
        };
        let entries = lib.search("");
        let wanted = argument.map(str::trim).filter(|a| !a.is_empty());
        let path = wanted
            .and_then(|w| {
                entries
                    .iter()
                    .find(|e| e.name.eq_ignore_ascii_case(w))
                    .or_else(|| entries.iter().find(|e| e.path.eq_ignore_ascii_case(w)))
            })
            .map(|e| e.path.clone())
            .or_else(|| b.selected.clone())
            .or_else(|| entries.first().map(|e| e.path.clone()));
        let read_only = b.company;
        let Some(path) = path else {
            self.message(Level::Info, "Save a macro first, then edit its parameters");
            return;
        };
        self.wb.macro_windows.editor.load(&lib, &path, read_only);
        self.wb.macro_windows.editor.open = true;
    }

    pub(in crate::app) fn macro_editor_window(&mut self, ctx: &egui::Context) {
        if !self.wb.macro_windows.editor.open {
            return;
        }
        let Some(lib) = self.wb.macro_windows.browser.library.clone() else {
            self.wb.macro_windows.editor.open = false;
            return;
        };
        let entries = lib.search("");
        let mut open = true;
        let mut pick: Option<String> = None;
        let mut save = false;
        let mut remove: Option<usize> = None;
        let mut add = false;
        let mut revert = false;
        let mut list_at: Option<egui::Rect> = None;
        let window = crate::app::panel::dialog(ctx, "Edit macro parameters", [640.0, 0.0])
            .id(crate::app::panel::keep_id(ctx, egui::Id::new("macro_editor")))
            .open(crate::app::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                let ed = &mut self.wb.macro_windows.editor;
                crate::app::window_help::add(
                    ui.ctx(),
                    "A parameter is asked for when the macro is placed. Use {name} in the macro's texts and device properties where its value goes.",
                );
                let row = ui.horizontal(|ui| {
                    ui.label("Macro list");
                    let mut names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
                    let mut at = entries
                        .iter()
                        .position(|e| ed.path.as_deref() == Some(e.path.as_str()))
                        .unwrap_or_else(|| {
                            names.push("Pick a macro");
                            names.len() - 1
                        });
                    if novo_theme::kit::dropdown(ui, "macro_editor_pick", &mut at, &names)
                        && let Some(e) = entries.get(at)
                    {
                        pick = Some(e.path.clone());
                    }
                });
                list_at = Some(row.response.rect);
                if ed.read_only {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        "Company macro: read-only",
                    );
                    crate::app::window_help::add(ui.ctx(), "Copy it to your macros to change it.");
                }
                ui.separator();
                novo_theme::widgets::section_label(ui, "Parameters");
                if ed.drafts.is_empty() {
                    ui.weak("This macro has no parameters.");
                }
                let read_only = ed.read_only;
                // Five columns need more room than a docked pane has, and a squeezed name box
                // cut "power" to "powe": a narrow pane lists each parameter's fields down.
                let narrow = ui.available_width() < WIDE_GRID;
                let columns = if narrow { 2 } else { 5 };
                egui::Grid::new("macro_editor_grid")
                    .num_columns(columns)
                    .spacing([8.0, 6.0])
                    .show(ui, |ui| {
                        if !narrow && !ed.drafts.is_empty() {
                            for h in ["Name", "Type", "Default", "Description", ""] {
                                ui.weak(h);
                            }
                            ui.end_row();
                        }
                        for (i, d) in ed.drafts.iter_mut().enumerate() {
                            let field = |ui: &mut egui::Ui, label: &str| {
                                if narrow {
                                    ui.weak(label);
                                }
                            };
                            let end = |ui: &mut egui::Ui| {
                                if narrow {
                                    ui.end_row();
                                }
                            };
                            field(ui, "Name");
                            ui.add_enabled(
                                !read_only,
                                egui::TextEdit::singleline(&mut d.name).desired_width(110.0),
                            );
                            end(ui);
                            field(ui, "Type");
                            let mut kind = d.kind;
                            ui.add_enabled_ui(!read_only, |ui| {
                                let kinds: Vec<(ParamKind, &str)> =
                                    ParamKind::ALL.iter().map(|k| (*k, k.label())).collect();
                                novo_theme::kit::dropdown_of_sized(ui, ("macro_param_kind", i), &mut kind, &kinds, 110.0);
                            });
                            if kind != d.kind {
                                d.set_kind(kind);
                            }
                            end(ui);
                            field(ui, "Default");
                            if d.kind == ParamKind::Switch {
                                let mut on = d.default == "yes";
                                if ui.add_enabled(!read_only, egui::Checkbox::new(&mut on, "")).changed() {
                                    d.default = if on { "yes" } else { "no" }.into();
                                }
                            } else {
                                ui.add_enabled(
                                    !read_only,
                                    egui::TextEdit::singleline(&mut d.default).desired_width(80.0),
                                );
                            }
                            end(ui);
                            field(ui, "Description");
                            ui.add_enabled(
                                !read_only,
                                egui::TextEdit::singleline(&mut d.description).desired_width(160.0),
                            );
                            end(ui);
                            field(ui, "");
                            if ui
                                .add_enabled(!read_only, egui::Button::new("Remove"))
                                .clicked()
                            {
                                remove = Some(i);
                            }
                            ui.end_row();
                        }
                    });
                ui.horizontal(|ui| {
                    if ui.add_enabled(!ed.read_only, egui::Button::new("Add parameter")).clicked() {
                        add = true;
                    }
                    let changed = ed.changed();
                    // A list that cannot be saved says why now, not on click.
                    let invalid = validate_parameters(&ed.drafts).err();
                    if ui
                        .add_enabled(
                            changed && !ed.read_only && invalid.is_none(),
                            egui::Button::new("Save"),
                        )
                        .clicked()
                    {
                        save = true;
                    }
                    if ui.add_enabled(changed, egui::Button::new("Revert")).clicked() {
                        revert = true;
                    }
                });
                if let Some(reason) = validate_parameters(&ed.drafts).err()
                    && !ed.read_only
                {
                    ui.colored_label(ui.visuals().error_fg_color, reason);
                }
                if !ed.dangling.is_empty() {
                    let names: Vec<String> =
                        ed.dangling.iter().map(|n| format!("{{{n}}}")).collect();
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        format!(
                            "No parameter named {}; it stays literal text",
                            names.join(", ")
                        ),
                    );
                }
                if let Some(error) = &ed.error {
                    ui.colored_label(ui.visuals().error_fg_color, error);
                }
                if !ed.status.is_empty() {
                    ui.weak(&ed.status);
                }
            });
        let _ = window;
        if let Some(rect) = list_at {
            self.anchor("macros.editor_list", rect, "Macro list");
        }
        let read_only = self.wb.macro_windows.browser.company;
        let ed = &mut self.wb.macro_windows.editor;
        if let Some(path) = pick {
            ed.load(&lib, &path, read_only);
        }
        if add {
            ed.add();
        }
        if let Some(i) = remove {
            ed.remove(i);
        }
        if revert && let Some(path) = ed.path.clone() {
            ed.load(&lib, &path, read_only);
        }
        let mut saved = false;
        if save {
            saved = ed.save(&lib);
        } else if add || remove.is_some() {
            ed.error = None;
            ed.refresh_dangling(&lib);
        }
        ed.open = open && ed.open;
        if saved {
            let list = self
                .wb
                .macro_windows
                .editor
                .drafts
                .iter()
                .map(|d| format!("{}={}", d.name.trim(), d.default.trim()))
                .collect();
            self.learn.macro_parameters = list;
        }
    }
}
