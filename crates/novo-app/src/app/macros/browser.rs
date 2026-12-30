//! The macro browser: the user's library of reusable circuits (`.kcmacro`
//! files), with search, folders, rename, move, trash and restore, and import
//! and export so a team can share them. The engine is
//! `novo_parts::MacroLibrary`; this file is the window over it.
//!
//! Reach it with `macro.browser` (Ctrl+K: "macro", "macros", "bibliotheek"),
//! or `macro.import` to pick a file straight away. Placing a macro belongs to
//! the `macro.place` window of the Macros thread, which the Place button
//! opens with the macro's name.

use std::path::{Path, PathBuf};

use eframe::egui;
use novo_parts::{
    Imported, MacroEntry, MacroLibrary, MacroUpdate, OnConflict, Thumbnail, macro_missing,
    macro_updates,
};

use crate::app::{Level, NovoApp};

/// State of the browser window.
pub(crate) struct MacroBrowser {
    pub(in crate::app) open: bool,
    /// The library shown; the per-user one unless a test or a company
    /// folder says otherwise.
    pub(in crate::app) library: Option<MacroLibrary>,
    /// The person's own library and the company folder (Preferences).
    user_library: Option<MacroLibrary>,
    company_library: Option<MacroLibrary>,
    /// Which of the two `library` is.
    pub(in crate::app) company: bool,
    /// The picture of the selected macro, with what it was built from.
    thumb: Option<(ThumbKey, Option<Thumbnail>)>,
    /// The mounting view of the selected macro, cached like the picture.
    mounting: Option<(ThumbKey, Option<novo_parts::MountingView>)>,
    started: bool,
    pub(in crate::app) query: String,
    /// Library path of the selected macro.
    pub(in crate::app) selected: Option<String>,
    /// The new name while renaming the selection.
    pub(in crate::app) renaming: Option<String>,
    /// What the last action did, shown under the list.
    pub(in crate::app) status: String,
}

/// One unreadable file as a row: the file name, then why.
pub(in crate::app) fn problem_line(e: &novo_parts::MacroError) -> String {
    use novo_parts::MacroError as E;
    let (path, reason) = match e {
        E::Format { path, reason } => (path, format!("not a macro file ({reason})")),
        E::TooNew { path, found, max } => (
            path,
            format!("made by a newer KoperCAD (format {found}, this one reads {max})"),
        ),
        E::Io { path, source } => (path, source.to_string()),
        other => return other.to_string(),
    };
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    format!("{name}: {reason}")
}

/// What a cached picture belongs to; any change rebuilds it.
type ThumbKey = (std::path::PathBuf, String, u32);

impl Default for MacroBrowser {
    fn default() -> Self {
        MacroBrowser {
            open: false,
            library: MacroLibrary::user(),
            user_library: MacroLibrary::user(),
            company_library: None,
            company: false,
            thumb: None,
            mounting: None,
            started: false,
            query: String::new(),
            selected: None,
            renaming: None,
            status: String::new(),
        }
    }
}

impl MacroBrowser {
    /// A browser over a given library (tests, a company folder).
    #[cfg(test)]
    pub(crate) fn with_library(library: MacroLibrary) -> Self {
        MacroBrowser {
            user_library: Some(library.clone()),
            library: Some(library),
            ..Default::default()
        }
    }

    /// Follows the Preferences setting: the company folder, if any. When it
    /// is cleared while shown, the browser goes back to the person's own.
    pub(in crate::app) fn set_company_folder(&mut self, folder: Option<&Path>) {
        let same = self.company_library.as_ref().map(MacroLibrary::root) == folder;
        if same {
            return;
        }
        self.company_library = folder.map(|f| MacroLibrary::new(f, "company"));
        if self.company_library.is_none() {
            self.company = false;
        }
        self.pick_library();
    }

    pub(in crate::app) fn show_company(&mut self, company: bool) {
        self.company = company && self.company_library.is_some();
        self.pick_library();
    }

    fn pick_library(&mut self) {
        self.library = if self.company {
            self.company_library.clone()
        } else {
            self.user_library.clone()
        };
        self.selected = None;
        self.renaming = None;
        self.thumb = None;
        self.mounting = None;
    }

    pub(in crate::app) fn has_company(&self) -> bool {
        self.company_library.is_some()
    }

    /// The picture of the selected macro, built when the pick, its revision
    /// or the library changed. `None` when nothing is selected or the file
    /// cannot be read.
    pub(in crate::app) fn thumbnail(&mut self) -> Option<&Thumbnail> {
        let (lib, sel) = (self.library.as_ref()?, self.selected.as_ref()?);
        let revision = lib.search("").iter().find(|e| &e.path == sel)?.revision;
        let key = (lib.root().to_path_buf(), sel.clone(), revision);
        if self.thumb.as_ref().is_none_or(|(k, _)| *k != key) {
            let built = lib
                .load(sel)
                .ok()
                .map(|f| novo_parts::thumbnail(&f.definition));
            self.thumb = Some((key, built));
        }
        self.thumb.as_ref().and_then(|(_, t)| t.as_ref())
    }

    /// The mounting view of the selected macro, if it carries one.
    pub(in crate::app) fn mounting(&mut self) -> Option<&novo_parts::MountingView> {
        let (lib, sel) = (self.library.as_ref()?, self.selected.as_ref()?);
        let revision = lib.search("").iter().find(|e| &e.path == sel)?.revision;
        let key = (lib.root().to_path_buf(), sel.clone(), revision);
        if self.mounting.as_ref().is_none_or(|(k, _)| *k != key) {
            let built = lib.load(sel).ok().and_then(|f| f.mounting());
            self.mounting = Some((key, built));
        }
        self.mounting.as_ref().and_then(|(_, m)| m.as_ref())
    }

    /// Newer library revisions of the macros the project was built from,
    /// from both libraries.
    pub(in crate::app) fn updates_for(&self, project: &novo_core::Project) -> Vec<MacroUpdate> {
        let sources: Vec<_> = project
            .block_definitions()
            .filter_map(|d| d.source.as_ref().map(|s| (d.name.as_str(), s)))
            .collect();
        [&self.user_library, &self.company_library]
            .into_iter()
            .flatten()
            .flat_map(|lib| macro_updates(lib, sources.iter().copied()))
            .collect()
    }

    /// Definitions of the project whose library file is gone, from the
    /// library that file was placed from.
    pub(in crate::app) fn missing_for(
        &self,
        project: &novo_core::Project,
    ) -> Vec<(String, String)> {
        let sources: Vec<_> = project
            .block_definitions()
            .filter_map(|d| d.source.as_ref().map(|s| (d.name.as_str(), s)))
            .collect();
        let mut out: Vec<_> = [&self.user_library, &self.company_library]
            .into_iter()
            .flatten()
            .flat_map(|lib| macro_missing(lib, sources.iter().copied()))
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// Copies the selected macro into the person's own library (a company
    /// macro is placed from there); the copy gets a free name.
    pub(in crate::app) fn copy_selected_to_user(&mut self) {
        let (Some(from), Some(to), Some(sel)) = (&self.library, &self.user_library, &self.selected)
        else {
            return;
        };
        self.status = match to.copy_from(from, sel, "", OnConflict::KeepBoth) {
            Ok(_) => "Copied to your macros".into(),
            Err(e) => format!("Copy failed: {e}"),
        };
    }

    /// Opens the window; the first time it also puts the starter macros in
    /// the library (it never overwrites anything).
    pub(in crate::app) fn show(&mut self) {
        self.open = true;
        if !self.started {
            self.started = true;
            if let Some(Err(e)) = self.library.as_ref().map(|l| l.install_standard()) {
                self.status = format!("Starter macros: {e}");
            }
        }
    }

    pub(in crate::app) fn entries(&self) -> Vec<MacroEntry> {
        self.library
            .as_ref()
            .map(|l| l.search(&self.query))
            .unwrap_or_default()
    }

    /// Files in the shown library that are not readable macros (broken, or
    /// from a newer KoperCAD), one line each: file name and reason. Shown as
    /// rows of their own so a macro is never silently missing.
    pub(in crate::app) fn problem_rows(&self) -> Vec<String> {
        if !self.query.trim().is_empty() {
            return Vec::new();
        }
        self.library
            .as_ref()
            .map(|l| l.problems().iter().map(problem_line).collect())
            .unwrap_or_default()
    }

    /// Imports a `.kcmacro` or `.kcmacropack`; macros whose name is taken
    /// are kept as copies, never replaced.
    /// Takes in a `.kcmacro` or pack file; `false` when nothing was taken in (the status says why).
    pub(in crate::app) fn import(&mut self, path: &Path) -> bool {
        let Some(lib) = &self.library else {
            return false;
        };
        let mut taken = false;
        self.status = match lib.import(path, "", OnConflict::KeepBoth) {
            Ok(done) => {
                let added = done
                    .iter()
                    .filter(|d| matches!(d, Imported::Added(_)))
                    .count();
                if let Some(Imported::Added(p)) = done.first() {
                    self.selected = Some(p.clone());
                }
                taken = true;
                format!("Imported {added} macro(s)")
            }
            Err(e) => format!("Import failed: {e}"),
        };
        taken
    }

    pub(in crate::app) fn export_selected(&mut self, dest: &Path) -> bool {
        let (Some(lib), Some(sel)) = (&self.library, &self.selected) else {
            return false;
        };
        let written = lib.export(sel, dest);
        let ok = written.is_ok();
        self.status = match written {
            Ok(()) => format!("Exported to {}", dest.display()),
            Err(e) => format!("Export failed: {e}"),
        };
        ok
    }

    /// Writes the macros shown (the whole library, or what the search
    /// matches) into one `.kcmacropack`, each with its folder.
    pub(in crate::app) fn export_pack(&mut self, dest: &Path) -> bool {
        let Some(lib) = &self.library else {
            return false;
        };
        let entries = lib.search(&self.query);
        if entries.is_empty() {
            self.status = "Nothing to export: no macros match.".into();
            return false;
        }
        let paths: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
        let written = lib.export_pack(&paths, dest);
        let ok = written.is_ok();
        self.status = match written {
            Ok(()) => format!(
                "Exported {} macro(s) as a pack to {}",
                paths.len(),
                dest.display()
            ),
            Err(e) => format!("Export failed: {e}"),
        };
        ok
    }

    pub(in crate::app) fn rename_selected(&mut self, name: &str) {
        if self.company {
            self.status = "Company macros are read-only; copy it to your macros first".into();
            return;
        }
        let (Some(lib), Some(sel)) = (&self.library, self.selected.clone()) else {
            return;
        };
        match lib.rename(&sel, name) {
            Ok(path) => {
                self.selected = Some(path);
                self.status = format!("Renamed to {name}");
            }
            Err(e) => self.status = format!("Rename failed: {e}"),
        }
    }

    pub(in crate::app) fn move_selected(&mut self, folder: &str) {
        if self.company {
            self.status = "Company macros are read-only; copy it to your macros first".into();
            return;
        }
        let (Some(lib), Some(sel)) = (&self.library, self.selected.clone()) else {
            return;
        };
        match lib.move_to(&sel, folder) {
            Ok(path) => {
                self.selected = Some(path);
                self.status = "Moved".into();
            }
            Err(e) => self.status = format!("Move failed: {e}"),
        }
    }

    /// Deleting is moving to the trash, so it can be undone from the list.
    pub(in crate::app) fn trash_selected(&mut self) {
        if self.company {
            self.status = "Company macros are read-only; copy it to your macros first".into();
            return;
        }
        let (Some(lib), Some(sel)) = (&self.library, self.selected.take()) else {
            return;
        };
        self.status = match lib.trash(&sel) {
            Ok(_) => "Moved to the trash".into(),
            Err(e) => format!("Delete failed: {e}"),
        };
    }

    pub(in crate::app) fn restore(&mut self, trash_path: &str) {
        let Some(lib) = &self.library else { return };
        match lib.restore(trash_path, "") {
            Ok(path) => {
                self.selected = Some(path);
                self.status = "Restored".into();
            }
            Err(e) => self.status = format!("Restore failed: {e}"),
        }
    }
}

impl NovoApp {
    /// Takes in the picked macro file and says how it went. A file that is refused takes the
    /// command back, so a lesson step that waits for the import does not tick on it.
    pub(in crate::app) fn macro_import_file(&mut self, path: &Path) {
        let taken = self.wb.macro_windows.browser.import(path);
        let status = self.wb.macro_windows.browser.status.clone();
        self.message(Level::Info, status);
        if taken {
            self.learn_file(crate::app::learn::files::FileWork::Read, "macro.import");
        } else {
            self.learn_command_failed("macro.import");
        }
    }

    /// `macro.import`: pick a file and import it, then show the browser.
    pub(in crate::app) fn macro_import(&mut self) {
        // The browser's Import button reaches here without `run_command`: a lesson step that
        // waits for the command hears it either way, and not when the dialog is cancelled.
        self.learn_command("macro.import");
        self.wb.macro_windows.browser.show();
        let picked = crate::dialogs::FileDialog::new()
            .set_title("Import macros")
            .add_filter("KoperCAD macros", &["kcmacro", "kcmacropack"])
            .pick_file();
        if let Some(path) = picked {
            self.macro_import_file(&path);
        } else {
            self.learn_command_failed("macro.import");
        }
    }

    /// `macro.export_pack`: pick a file and write the library's macros (or
    /// those the browser's search shows) into one pack, then show the browser.
    pub(in crate::app) fn macro_export_pack(&mut self) {
        self.wb.macro_windows.browser.show();
        let picked = crate::dialogs::FileDialog::new()
            .set_title("Export macro pack")
            .add_filter("KoperCAD macro pack", &["kcmacropack"])
            .set_file_name("macros.kcmacropack")
            .save_file();
        if let Some(path) = picked {
            if self.wb.macro_windows.browser.export_pack(&path) {
                self.learn_file(crate::app::learn::files::FileWork::Written, "");
            }
            let status = self.wb.macro_windows.browser.status.clone();
            self.message(Level::Info, status);
        }
    }

    /// Renames the project's definition `name` to `name (rev N)`, so the
    /// library's newer macro of that name can be placed without the
    /// duplicate-name refusal. Placed circuits keep the old definition.
    pub(in crate::app) fn set_old_macro_aside(&mut self, name: &str, revision: u32) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let Some(id) = doc.project().block_definition_by_name(name).map(|d| d.id) else {
            return;
        };
        let mut new_name = format!("{name} (rev {revision})");
        let mut n = 2;
        while doc.project().block_definition_by_name(&new_name).is_some() {
            new_name = format!("{name} (rev {revision}) {n}");
            n += 1;
        }
        let renamed = new_name.clone();
        let result = doc.transact("Set old macro copy aside", |tx| {
            tx.update::<novo_core::BlockDefinition>(id, |d| d.name = renamed)
        });
        match result {
            Ok((_, changes)) => {
                self.changed_outside_canvas(&changes);
                self.message(
                    Level::Info,
                    format!("{name} is now {new_name}; place the macro again for the new revision"),
                );
            }
            Err(e) => self.refuse_tool(Level::Warning, format!("Could not rename {name}: {e}")),
        }
    }

    pub(in crate::app) fn macro_browser_window(&mut self, ctx: &egui::Context) {
        if !self.wb.macro_windows.browser.open {
            return;
        }
        let mut open = true;
        let mut import = false;
        let mut export_pack = false;
        let mut export_button = None;
        let mut edit: Option<String> = None;
        let mut export: Option<PathBuf> = None;
        let mut place: Option<String> = None;
        let mut retire: Option<(String, u32)> = None;
        let company_folder = self.settings.company_macros.clone();
        self.wb
            .macro_windows
            .browser
            .set_company_folder(company_folder.as_deref());
        let updates = self
            .backend
            .document()
            .map(|d| self.wb.macro_windows.browser.updates_for(d.project()))
            .unwrap_or_default();
        let missing: Vec<(String, String)> = self
            .document()
            .map(|d| self.wb.macro_windows.browser.missing_for(d.project()))
            .unwrap_or_default();
        let window = crate::app::panel::dialog(ctx, "Macros", [520.0, 520.0])
            .scroll([false, true])
            .id(crate::app::panel::keep_id(ctx, egui::Id::new("macro_browser")))
            .open(crate::app::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                let b = &mut self.wb.macro_windows.browser;
                let Some(lib) = b.library.clone() else {
                    ui.label("No profile folder is available for macros on this machine.");
                    return;
                };
                novo_theme::widgets::section_label(ui, "Macro library");
                if b.has_company() {
                    ui.horizontal(|ui| {
                        let company = b.company;
                        if ui.selectable_label(!company, "My macros").clicked() {
                            b.show_company(false);
                        }
                        if ui.selectable_label(company, "Company").clicked() {
                            b.show_company(true);
                        }
                    });
                }
                let lib = b.library.clone().unwrap_or(lib);
                ui.horizontal(|ui| {
                    ui.label("Search");
                    ui.text_edit_singleline(&mut b.query);
                });
                ui.weak(format!("Library: {}", lib.root().display()));
                // Import, Export pack and what they just did sit above the list: with
                // Learn and the Inspector stacked they were below the fold (F14-8).
                ui.horizontal(|ui| {
                    if ui.button("Import...").clicked() {
                        import = true;
                    }
                    if ui
                        .button("Export pack...")
                        .on_hover_text(
                            "All macros shown (narrow with Search) in one .kcmacropack file",
                        )
                        .clicked()
                    {
                        export_pack = true;
                    }
                    let trashed = lib.trashed();
                    if !trashed.is_empty() {
                        ui.menu_button(format!("Trash ({})", trashed.len()), |ui| {
                            for t in trashed {
                                let name = t.trim_start_matches(".trash/").to_string();
                                if ui.button(format!("Restore {name}")).clicked() {
                                    b.restore(&t);
                                    ui.close();
                                }
                            }
                        });
                    }
                });
                if !b.status.is_empty() {
                    ui.weak(&b.status);
                }
                ui.separator();
                let entries = b.entries();
                let problems = b.problem_rows();
                // On a short screen the list and the picture give room, so the
                // buttons under them are in view without scrolling.
                let screen = ui.ctx().content_rect().height();
                // Unreadable files sit above the list, so they never push the
                // macros out of its small scroll area.
                for line in &problems {
                    ui.colored_label(crate::theme::ui_palette().error, line);
                }
                egui::ScrollArea::vertical()
                    .max_height((screen * 0.2).clamp(90.0, 220.0))
                    .id_salt("macro_list")
                    .show(ui, |ui| {
                        if entries.is_empty() && problems.is_empty() {
                            ui.weak("No macros match.");
                        }
                        let mut folder = String::new();
                        for e in &entries {
                            if e.folder != folder {
                                folder = e.folder.clone();
                                let label = if folder.is_empty() {
                                    "Top level"
                                } else {
                                    &folder
                                };
                                novo_theme::widgets::section_label(ui, label);
                            }
                            let selected = b.selected.as_deref() == Some(e.path.as_str());
                            if ui
                                .selectable_label(selected, format!("{}  ({})", e.name, e.members))
                                .on_hover_text(&e.description)
                                .clicked()
                            {
                                b.selected = Some(e.path.clone());
                                b.renaming = None;
                            }
                        }
                    });
                ui.separator();
                let current = entries
                    .iter()
                    .find(|e| b.selected.as_deref() == Some(e.path.as_str()))
                    .cloned();
                if let Some(e) = current {
                    novo_theme::widgets::section_label(ui, "Selected");
                    ui.strong(&e.name);
                    if !e.description.is_empty() {
                        crate::app::window_help::add(ui.ctx(), e.description.clone());
                    }
                    ui.weak(format!(
                        "{} symbols and wires \u{b7} {} parts \u{b7} {} parameters \u{b7} rev {}{}{}",
                        e.members,
                        e.parts,
                        e.parameters,
                        e.revision,
                        if e.author.is_empty() {
                            String::new()
                        } else {
                            format!(", by {}", e.author)
                        },
                        if e.tags.is_empty() {
                            String::new()
                        } else {
                            format!(" \u{b7} {}", e.tags.join(", "))
                        },
                    ));
                    let read_only = b.company;
                    if read_only {
                        ui.horizontal_wrapped(|ui| {
                            ui.colored_label(
                                crate::theme::ui_palette().warning,
                                "Company macro: read-only",
                            );
                            if ui
                                .button("Copy to my macros")
                                .on_hover_text("Place it from your own library")
                                .clicked()
                            {
                                b.copy_selected_to_user();
                            }
                        });
                    }
                    ui.horizontal_wrapped(|ui| {
                        if let Some(name) = &mut b.renaming {
                            let edit = ui.text_edit_singleline(name);
                            let done = ui.button("Rename").clicked()
                                || (edit.lost_focus()
                                    && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                            if done {
                                let new = name.clone();
                                b.renaming = None;
                                b.rename_selected(&new);
                            }
                        } else {
                            if ui
                                .add_enabled(!read_only, egui::Button::new("Rename"))
                                .clicked()
                            {
                                b.renaming = Some(e.name.clone());
                            }
                            let mut folders = lib.folders();
                            folders.insert(0, String::new());
                            ui.add_enabled_ui(!read_only, |ui| {
                            // ui-lint: allow raw-combo-box (an action list, nothing is selected)
                            egui::ComboBox::from_id_salt("macro_move")
                                .selected_text("Move to...")
                                .show_ui(ui, |ui| {
                                    for f in folders {
                                        let label = if f.is_empty() {
                                            "Top level".to_string()
                                        } else {
                                            f.clone()
                                        };
                                        if ui.selectable_label(f == e.folder, label).clicked() {
                                            b.move_selected(&f);
                                        }
                                    }
                                });
                            });
                            let button = ui.button("Export...");
                            if button.clicked() {
                                export = crate::dialogs::FileDialog::new()
                                    .set_title("Export macro")
                                    .add_filter("KoperCAD macro", &["kcmacro"])
                                    .set_file_name(format!("{}.kcmacro", e.name))
                                    .save_file();
                            }
                            export_button = Some(button);
                            if ui
                                .add_enabled(!read_only, egui::Button::new("Edit parameters..."))
                                .on_hover_text("Define, change and remove the macro's parameters")
                                .clicked()
                            {
                                edit = Some(e.path.clone());
                            }
                            if !read_only && ui.button("Place…").clicked() {
                                place = Some(e.name.clone());
                            }
                            if ui
                                .add_enabled(!read_only, egui::Button::new("Delete"))
                                .clicked()
                            {
                                b.trash_selected();
                            }
                        }
                    });
                    // The buttons come before the picture and the mounting details, so a small
                    // docked window still shows Export... (B5-04).
                    if let Some(thumb) = b.thumbnail() {
                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(
                                ui.available_width().min(320.0),
                                (screen * 0.1).clamp(60.0, 120.0),
                            ),
                            egui::Sense::hover(),
                        );
                        super::thumb::paint(ui, rect, thumb);
                    }
                    if let Some(view) = b.mounting() {
                        egui::CollapsingHeader::new(super::mounting::HEADER)
                            .id_salt("macro_mounting")
                            .show(ui, |ui| super::mounting::show(ui, view, &[]));
                    }
                } else {
                    ui.weak("Select a macro.");
                    crate::app::window_help::add(
                        ui.ctx(),
                        "Files that cannot be read show in red above the list.",
                    );
                }
                if !missing.is_empty() {
                    ui.separator();
                    novo_theme::widgets::section_label(ui, "Not in your library");
                    for (def, path) in &missing {
                        ui.colored_label(
                            crate::theme::ui_palette().error,
                            format!("{def}: {path} is not in your library any more"),
                        );
                    }
                }
                if !updates.is_empty() {
                    ui.separator();
                    novo_theme::widgets::section_label(ui, "Newer in the library");
                    crate::app::window_help::add(
                        ui.ctx(),
                        "This project holds older copies. Setting one aside renames it, so placing the macro again brings the new revision; circuits already placed keep the old one.",
                    );
                    for u in &updates {
                        ui.horizontal(|ui| {
                            ui.label(format!(
                                "{}: revision {} in the project, {} in the library",
                                u.definition, u.project_revision, u.library_revision
                            ));
                            if ui.button("Set old copy aside").clicked() {
                                retire = Some((u.definition.clone(), u.project_revision));
                            }
                        });
                    }
                }
            });
        if let Some(button) = export_button {
            self.anchor_response("macros.export", &button, "Export...");
        }
        if let Some(window) = window {
            self.anchor("macros.window", window.response.rect, "Macros");
        }
        if let Some(dest) = export
            && self.wb.macro_windows.browser.export_selected(&dest)
        {
            self.learn_file(crate::app::learn::files::FileWork::Written, "");
        }
        if import {
            self.learn_command("macro.import");
            self.macro_import();
        }
        if export_pack {
            self.learn_command("macro.export_pack");
            self.macro_export_pack();
        }
        if let Some(name) = edit {
            self.learn_command("macro.edit");
            self.open_macro_editor(Some(&name));
        }
        if let Some(name) = place {
            self.open_macro_place(Some(&name));
        }
        if let Some((name, revision)) = retire {
            self.set_old_macro_aside(&name, revision);
        }
        self.wb.macro_windows.browser.open = open && self.wb.macro_windows.browser.open;
    }
}
