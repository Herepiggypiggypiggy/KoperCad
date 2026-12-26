//! Parts commands that used to be engine only: the bulk import of a folder
//! of maker catalog files (`parts.import_folder`, what `kopercad-cli parts`
//! does), and filling devices with parts (`parts.auto_assign`,
//! `parts.clear`, `parts.remove_unused`).
//!
//! Everything lives under the user's profile (`%APPDATA%\KoperCAD`): the
//! catalog, its inbox and the library. No admin rights, no maker site is
//! contacted (docs/PARTS-BULK-IMPORT.md).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use eframe::egui;
use novo_core::DeviceId;
use novo_parts::{
    Catalog, CatalogPart, Confidence, InboxOptions, InboxReport, assign_choices, clear_parts,
    default_inbox, import_inbox, prepare_inbox, propose_parts_for, remove_unused_parts,
    unused_parts,
};

use crate::app::part_picker::selected_devices;
use crate::app::revisions::today;
use crate::app::{Level, NovoApp};

/// The result of a bulk import, shown until closed.
pub(crate) struct BulkReport {
    pub(in crate::app) folder: PathBuf,
    pub(in crate::app) text: String,
    pub(in crate::app) rejected: usize,
}

/// One part a device could get, as the dialog lists it.
struct AssignOption {
    part: CatalogPart,
    confidence: Confidence,
    reason: String,
    /// The part's size could not be compared with the device.
    size_unchecked: bool,
}

/// One device in the "Assign parts to all devices" dialog.
struct AssignRow {
    device: DeviceId,
    tag: String,
    /// Best first (see `propose_parts`), at most [`MAX_OPTIONS`].
    options: Vec<AssignOption>,
    /// The option that will be assigned; `None` skips the device.
    chosen: Option<usize>,
    /// Rows that offer exactly the same parts share a group number, read
    /// once when the dialog opens (see [`group_alike`]).
    group: usize,
    /// How many other rows are in this row's group.
    alike: usize,
}

/// Most parts one device's list offers; the Parts window has the rest.
const MAX_OPTIONS: usize = 25;

/// Proposals waiting for the person's choices.
pub(crate) struct AutoAssignPreview {
    rows: Vec<AssignRow>,
    /// Tags of devices for which no catalog part fits at all.
    none: Vec<String>,
}

impl AutoAssignPreview {
    fn chosen_count(&self) -> usize {
        self.rows.iter().filter(|r| r.chosen.is_some()).count()
    }

    /// What the dialog will do: the part chosen for each device.
    fn choices(&self) -> Vec<(DeviceId, &CatalogPart)> {
        self.rows
            .iter()
            .filter_map(|r| Some((r.device, &r.options[r.chosen?].part)))
            .collect()
    }
}

/// Opens a folder in the system file manager (per user, no elevation).
pub(crate) fn open_folder(path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path).map_err(|e| format!("{}: {e}", path.display()))?;
    crate::app::system_open::open_path(path)
        .map_err(|e| format!("could not open {}: {e}", path.display()))
}

/// A part that may be ticked for the person: its kind agrees and, where the
/// part is chosen by size, the size was compared.
fn is_sure(option: &AssignOption) -> bool {
    option.confidence != Confidence::Unsure && !option.size_unchecked
}

/// Gives rows that offer exactly the same parts (96 identical channels of a
/// macro) one group number and counts the others in each group, once when
/// the dialog opens, not on every frame.
fn group_alike(rows: &mut [AssignRow]) {
    let mut groups: HashMap<Vec<(&str, &str)>, usize> = HashMap::new();
    let ids: Vec<usize> = rows
        .iter()
        .map(|row| {
            let offer: Vec<(&str, &str)> = row
                .options
                .iter()
                .map(|o| (o.part.manufacturer.as_str(), o.part.order_number.as_str()))
                .collect();
            let next = groups.len();
            *groups.entry(offer).or_insert(next)
        })
        .collect();
    let mut sizes = vec![0usize; groups.len()];
    for id in &ids {
        sizes[*id] += 1;
    }
    for (row, id) in rows.iter_mut().zip(ids) {
        row.group = id;
        row.alike = sizes[id] - 1;
    }
}

/// Gives every row in row `at`'s group the part chosen on row `at`. Returns
/// how many other rows were set.
fn apply_to_alike(rows: &mut [AssignRow], at: usize) -> usize {
    let Some(chosen) = rows[at].chosen else {
        return 0;
    };
    let group = rows[at].group;
    let mut set = 0;
    for (i, row) in rows.iter_mut().enumerate() {
        if i != at && row.group == group && row.chosen != Some(chosen) {
            row.chosen = Some(chosen);
            set += 1;
        }
    }
    set
}

/// The option a row takes when its tick is set: the sure one, else the first.
fn best_sure(row: &AssignRow) -> Option<usize> {
    let mut sure_options = row.options.iter().enumerate().filter(|(_, o)| is_sure(o));
    match (sure_options.next(), sure_options.next()) {
        (Some((at, _)), None) => Some(at),
        _ => None,
    }
}

/// More than one sure part fits, so nothing is ticked on the user's behalf.
fn several_sure(row: &AssignRow) -> bool {
    row.options.iter().filter(|o| is_sure(o)).count() > 1
}

fn confidence_colour(p: &novo_theme::Palette, c: Confidence) -> egui::Color32 {
    match c {
        Confidence::Certain => p.success,
        Confidence::Likely => p.text_secondary,
        Confidence::Unsure => p.text_secondary,
    }
}

/// `-T1, -T2 and 4 more`.
fn tag_list(tags: &[String]) -> String {
    const SHOWN: usize = 8;
    if tags.len() <= SHOWN {
        tags.join(", ")
    } else {
        format!(
            "{} and {} more",
            tags[..SHOWN].join(", "),
            tags.len() - SHOWN
        )
    }
}

/// `dir/name`, or `dir/stem (2).ext`, `(3)`... when that file exists.
pub(in crate::app) fn free_name(dir: &Path, name: &std::ffi::OsStr) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let as_path = Path::new(name);
    let stem = as_path.file_stem().unwrap_or(name).to_string_lossy();
    let ext = as_path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    (2..)
        .map(|n| dir.join(format!("{stem} ({n}){ext}")))
        .find(|p| !p.exists())
        .expect("an unused number exists")
}

/// Creates the inbox when missing and imports it.
pub(in crate::app) fn prepare_and_import_inbox(
    app: &mut NovoApp,
    inbox: &Path,
) -> Result<(), String> {
    prepare_inbox(inbox).map_err(|e| format!("Parts inbox: {e}"))?;
    app.bulk_import_from(inbox, None);
    Ok(())
}

/// The one-line summary of a run, for the status messages.
pub(crate) fn summary_line(report: &InboxReport) -> String {
    let rejected = report.rejected.len();
    let mut s = format!(
        "Parts import: {} read, {} new, catalog now {} parts",
        report.total_read(),
        report.total_added(),
        report.catalog_size
    );
    if rejected > 0 {
        s.push_str(&format!(", {rejected} file(s) with no parts"));
    }
    s
}

impl NovoApp {
    /// The command `parts.import_folder`: asks for a folder of catalog files
    /// (BMEcat, CSV, ZIP) and imports it. The picker opens in the default
    /// inbox, which is created with a folder per maker first.
    pub(in crate::app) fn import_parts_folder(&mut self) {
        let inbox = default_inbox();
        if let Some(dir) = &inbox {
            match prepare_inbox(dir) {
                Ok(_) => self.parts_job_ok("inbox"),
                Err(e) => self.parts_job_failed(
                    "inbox",
                    novo_flags::Severity::Yellow,
                    "Parts inbox",
                    e.to_string(),
                ),
            }
        }
        let mut dialog = crate::dialogs::FileDialog::new()
            .set_title("Folder with catalog files (BMEcat, CSV, ZIP)");
        if let Some(dir) = inbox.filter(|d| d.is_dir()) {
            dialog = dialog.set_directory(dir);
        }
        if let Some(folder) = dialog.pick_folder() {
            self.bulk_import_from(&folder, None);
        }
    }

    /// Imports every catalog file under `folder` into the catalog at
    /// `catalog_path` (default: the user's catalog) and shows the result.
    pub(crate) fn bulk_import_from(&mut self, folder: &Path, catalog_path: Option<&Path>) -> bool {
        let opts = InboxOptions {
            today: today(),
            dry_run: false,
        };
        if folder.is_file() {
            let name = folder
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            self.parts_job_failed(
                "import",
                novo_flags::Severity::Red,
                "Parts import",
                format!(
                    "{name} is a file, not a folder. To import one CSV or Excel file use File > Import... > Import parts table."
                ),
            );
            return false;
        }
        match import_inbox(folder, catalog_path, &opts) {
            Ok(report) => {
                self.parts_job_ok("import");
                self.message(Level::Info, summary_line(&report));
                self.wb.parts_ui.bulk = Some(BulkReport {
                    folder: folder.to_owned(),
                    text: report.render(),
                    rejected: report.rejected.len(),
                });
                if catalog_path.is_none() {
                    self.reload_parts_catalog();
                }
                true
            }
            Err(e) => {
                self.parts_job_failed(
                    "import",
                    novo_flags::Severity::Red,
                    "Parts import",
                    e.to_string(),
                );
                false
            }
        }
    }

    /// Copies catalog files into the inbox and imports it. Used by the
    /// Parts window button and by a file dropped with no part selected.
    pub(in crate::app) fn import_catalog_files(&mut self, files: &[PathBuf]) {
        let Some(inbox) = default_inbox() else {
            self.parts_job_failed(
                "inbox",
                novo_flags::Severity::Red,
                "Parts inbox",
                "No profile folder for the parts inbox",
            );
            return;
        };
        if let Err(e) = prepare_inbox(&inbox) {
            self.parts_job_failed(
                "inbox",
                novo_flags::Severity::Red,
                "Parts inbox",
                e.to_string(),
            );
            return;
        }
        for file in files {
            let Some(name) = file.file_name() else {
                continue;
            };
            // A file inside the inbox stays where it is.
            if file.starts_with(&inbox) {
                continue;
            }
            // The file name picks the maker (recipes match the name), so the
            // file goes in the inbox root.
            // A file already there with that name is kept: the copy gets a
            // number (`parts (2).csv`).
            let target = free_name(&inbox, name);
            if let Err(e) = std::fs::copy(file, &target) {
                self.parts_job_failed(
                    "inbox",
                    novo_flags::Severity::Red,
                    "File not copied",
                    format!("Could not copy {}: {e}", file.display()),
                );
            }
        }
        self.bulk_import_from(&inbox, None);
    }

    /// Reloads the open Parts window's catalog from disk.
    fn reload_parts_catalog(&mut self) {
        if let Some(win) = self.wb.parts_ui.window.as_mut() {
            match Catalog::load_default() {
                Ok(c) => {
                    win.set_catalog(c);
                    self.parts_job_ok("catalog");
                }
                Err(e) => self.parts_job_failed(
                    "catalog",
                    novo_flags::Severity::Red,
                    "Parts catalog",
                    e.to_string(),
                ),
            }
        }
    }

    pub(in crate::app) fn parts_bulk_dialog(&mut self, ctx: &egui::Context) {
        let Some(report) = &self.wb.parts_ui.bulk else {
            return;
        };
        let mut close = false;
        let mut open_inbox = false;
        let modal =
            crate::app::panel::modal(ctx, "parts_bulk", "Parts import", [640.0, 540.0], |ui| {
                ui.weak(format!("Folder: {}", report.folder.display()));
                if report.rejected > 0 {
                    let flag = crate::app::parts::flags::RowFlag::new(
                        novo_flags::Severity::Yellow,
                        "Files without parts",
                        [format!(
                            "{} file(s) held no parts, see the list below",
                            report.rejected
                        )],
                    );
                    ui.horizontal(|ui| {
                        crate::app::parts::flags::inline(ui, &flag);
                        ui.label(format!("{} without parts", report.rejected));
                    });
                }
                // The buttons come first so a narrow docked pane never hides them.
                ui.horizontal(|ui| {
                    close = ui.button("Close").clicked();
                    open_inbox = ui.button("Open inbox folder").clicked();
                });
                ui.add_space(4.0);
                // The per-maker table keeps its columns (it scrolls sideways, with a
                // scroll bar that stays visible); the lines under it wrap, so no
                // sentence is cut off at the edge of a narrow pane.
                let (table, rest) = report
                    .text
                    .split_once("\n\n")
                    .unwrap_or((report.text.as_str(), ""));
                // The window or pane scrolls the whole form, so no inner height limit.
                egui::ScrollArea::horizontal()
                    .id_salt("parts_bulk_table")
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(egui::RichText::new(table).monospace())
                                .wrap_mode(egui::TextWrapMode::Extend),
                        );
                    });
                if !rest.is_empty() {
                    ui.add_space(6.0);
                    ui.add(
                        egui::Label::new(egui::RichText::new(rest).monospace())
                            .wrap_mode(egui::TextWrapMode::Wrap),
                    );
                }
            });
        if open_inbox && let Some(dir) = default_inbox() {
            match open_folder(&dir) {
                Ok(_) => self.parts_job_ok("import"),
                Err(e) => {
                    self.parts_job_failed("import", novo_flags::Severity::Red, "Parts import", e)
                }
            }
        }
        if close || modal.should_close() {
            self.wb.parts_ui.bulk = None;
        }
    }

    /// The command `parts.auto_assign`: works out the proposals and shows
    /// them; nothing changes until Accept all.
    pub(in crate::app) fn start_auto_assign(&mut self) {
        let catalog = match Catalog::load_default() {
            Ok(c) => {
                self.parts_job_ok("catalog");
                c
            }
            Err(e) => {
                self.parts_job_failed(
                    "catalog",
                    novo_flags::Severity::Red,
                    "Parts catalog",
                    e.to_string(),
                );
                Catalog::starter()
            }
        };
        self.start_auto_assign_with(&catalog);
    }

    pub(crate) fn start_auto_assign_with(&mut self, catalog: &Catalog) {
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            self.message(Level::Info, "Open a project to assign parts");
            return;
        };
        let loads = novo_checks::motor_loads(project);
        let proposals = propose_parts_for(catalog, project, None, &loads);
        let mut rows: Vec<AssignRow> = proposals
            .iter()
            .filter_map(|p| {
                let device = project.device(p.device)?;
                let chosen = p
                    .default_choice()
                    .and_then(|best| {
                        p.candidates
                            .iter()
                            .position(|c| std::ptr::eq(c.part, best.part))
                    })
                    .filter(|&at| at < MAX_OPTIONS);
                Some(AssignRow {
                    device: p.device,
                    tag: device.tag.to_string(),
                    options: p
                        .candidates
                        .iter()
                        .take(MAX_OPTIONS)
                        .map(|c| AssignOption {
                            part: c.part.clone(),
                            confidence: c.confidence,
                            reason: c.reason.clone(),
                            size_unchecked: c.size_unchecked,
                        })
                        .collect(),
                    chosen,
                    group: 0,
                    alike: 0,
                })
            })
            .collect();
        // `propose_parts` never returns a proposal with no candidates, so a
        // device without a proposal is one with no fitting catalog part.
        group_alike(&mut rows);
        let mut none: Vec<&novo_core::Device> = project
            .devices()
            .filter(|d| {
                d.parts.is_empty()
                    && d.kind != novo_core::DeviceKind::TerminalStrip
                    && !proposals.iter().any(|p| p.device == d.id)
            })
            .collect();
        none.sort_by(|a, b| novo_core::natural_cmp(&a.tag.to_string(), &b.tag.to_string()));
        let none: Vec<String> = none.iter().map(|d| d.tag.to_string()).collect();
        if rows.is_empty() && none.is_empty() {
            self.message(Level::Info, "Every device already has a part");
            return;
        }
        self.wb.parts_ui.auto_assign = Some(AutoAssignPreview { rows, none });
    }

    /// Applies the previewed choices as one undo step.
    pub(crate) fn confirm_auto_assign(&mut self) -> bool {
        let Some(preview) = self.wb.parts_ui.auto_assign.take() else {
            return false;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return false;
        };
        let count = preview.chosen_count();
        let Some(command) = assign_choices(project, &preview.choices()) else {
            self.message(Level::Info, "No part chosen, nothing changed");
            return false;
        };
        match self.execute(command) {
            Some(Ok(_)) => {
                self.parts_job_ok("assign");
                self.message(Level::Info, format!("Assigned parts to {count} device(s)"));
                true
            }
            Some(Err(e)) => {
                self.parts_job_failed(
                    "assign",
                    novo_flags::Severity::Red,
                    "Parts not assigned",
                    e.to_string(),
                );
                false
            }
            None => false,
        }
    }

    pub(in crate::app) fn auto_assign_dialog(&mut self, ctx: &egui::Context) {
        let Some(preview) = &mut self.wb.parts_ui.auto_assign else {
            return;
        };
        let palette = crate::theme::ui_palette();
        let (mut go, mut cancel) = (false, false);
        let modal = crate::app::panel::modal_fill(
            ctx,
            "auto_assign",
            "Assign parts to all devices",
            [780.0, 560.0],
            |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Tick the devices that get a part and pick the part. Only parts that are \
                 sure are ticked; a part of another kind is never offered.",
                );
                ui.add_space(4.0);
                if preview.rows.is_empty() {
                    crate::app::window_help::add(
                        ui.ctx(),
                        "No part in the catalog fits any of the devices without a part.",
                    );
                }
                ui.horizontal(|ui| {
                    if !preview.rows.is_empty() && ui.small_button("Tick sure parts").clicked() {
                        for row in &mut preview.rows {
                            row.chosen = best_sure(row);
                        }
                    }
                    if !preview.rows.is_empty() && ui.small_button("Tick all").clicked() {
                        for row in &mut preview.rows {
                            row.chosen = Some(best_sure(row).unwrap_or(0));
                        }
                    }
                    if !preview.rows.is_empty() && ui.small_button("Untick all").clicked() {
                        for row in &mut preview.rows {
                            row.chosen = None;
                        }
                    }
                });
                crate::app::panel::fill_above(ui, 96.0, |ui| {
                    // What the other columns need is left for them; a long part name is
                    // cut in its box instead of widening the table.
                    let part_width = (ui.available_width() - 380.0).clamp(230.0, 520.0);
                    egui::Grid::new("auto_assign_rows")
                        .num_columns(5)
                        .spacing([10.0, 6.0])
                        .striped(true)
                        .show(ui, |ui| {
                            if !preview.rows.is_empty() {
                                for h in ["", "Device", "Part", "Match", "Why"] {
                                    ui.label(egui::RichText::new(h).strong());
                                }
                                ui.end_row();
                            }
                            let mut copy_from: Option<usize> = None;
                            for (row_at, row) in preview.rows.iter_mut().enumerate() {
                                let mut on = row.chosen.is_some();
                                if ui.checkbox(&mut on, "").changed() {
                                    row.chosen = on.then(|| best_sure(row).unwrap_or(0));
                                }
                                ui.monospace(&row.tag);
                                let shown = row.chosen.unwrap_or(0);
                                let label = |o: &AssignOption| {
                                    format!("{} {}", o.part.manufacturer, o.part.order_number)
                                };
                                let texts: Vec<String> = row
                                    .options
                                    .iter()
                                    .map(|o| {
                                        format!(
                                            "{}  ({}) {}",
                                            label(o),
                                            o.confidence.label(),
                                            o.part.description
                                        )
                                    })
                                    .collect();
                                let names: Vec<&str> = texts.iter().map(String::as_str).collect();
                                let mut at = shown;
                                let (part_box, picked) = novo_theme::kit::dropdown_clipped(
                                    ui,
                                    ("auto_assign_part", row.device),
                                    &mut at,
                                    &names,
                                    part_width,
                                );
                                part_box.on_hover_text(names[shown]);
                                if picked {
                                    row.chosen = Some(at);
                                }
                                let o = &row.options[shown];
                                ui.horizontal(|ui| {
                                    if row.chosen.is_some()
                                        && row.alike > 0
                                        && ui
                                            .small_button(format!("Same for {}", row.alike))
                                            .on_hover_text("Give this part to the other devices that offer the same parts")
                                            .clicked()
                                    {
                                        copy_from = Some(row_at);
                                    }
                                    if o.confidence == Confidence::Unsure {
                                        let flag = crate::app::parts::flags::RowFlag::new(
                                            novo_flags::Severity::Yellow,
                                            "Part not certain",
                                            [o.reason.clone()],
                                        );
                                        crate::app::parts::flags::inline(ui, &flag);
                                    }
                                    // "Certain" next to "several parts fit" reads as a
                                    // contradiction: the kind is certain, the part is not.
                                    let pick = row.chosen.is_none() && several_sure(row);
                                    ui.colored_label(
                                        if pick {
                                            palette.text_secondary
                                        } else {
                                            confidence_colour(palette, o.confidence)
                                        },
                                        if pick {
                                            "Pick one"
                                        } else {
                                            o.confidence.label()
                                        },
                                    );
                                });
                                let why = if row.chosen.is_none() && several_sure(row) {
                                    format!("{}. Several parts fit: pick one to tick.", o.reason)
                                } else {
                                    o.reason.clone()
                                };
                                // One line: a wrapped reason in the last column was squeezed to a
                                // few letters wide and made every row a tall strip, which pushed
                                // "Same for N" out of reach. The whole reason is on hover.
                                ui.add(egui::Label::new(egui::RichText::new(&why).weak()).truncate())
                                    .on_hover_text(why);
                                ui.end_row();
                            }
                            if let Some(at) = copy_from {
                                apply_to_alike(&mut preview.rows, at);
                            }
                        });
                });
                if !preview.none.is_empty() {
                    ui.add_space(4.0);
                    let flag = crate::app::parts::flags::RowFlag::new(
                        novo_flags::Severity::Yellow,
                        "No part fits",
                        [format!(
                            "No part in the catalog fits {}: {}. Add one in the Parts window.",
                            preview.none.len(),
                            tag_list(&preview.none)
                        )],
                    );
                    ui.horizontal(|ui| {
                        crate::app::parts::flags::inline(ui, &flag);
                        let n = preview.none.len();
                        ui.label(format!(
                            "{n} device{}: no part fits",
                            if n == 1 { "" } else { "s" }
                        ));
                    });
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let n = preview.chosen_count();
                    ui.add_enabled_ui(n > 0, |ui| {
                        let text = format!("Assign {n} part{}", if n == 1 { "" } else { "s" });
                        go = novo_theme::widgets::primary_button(ui, &text).clicked();
                    });
                    cancel = novo_theme::widgets::ghost_button(
                        ui,
                        if preview.rows.is_empty() {
                            "Close"
                        } else {
                            "Cancel"
                        },
                    )
                    .clicked();
                });
            },
        );
        if go {
            self.confirm_auto_assign();
        } else if cancel || modal.should_close() {
            self.wb.parts_ui.auto_assign = None;
        }
    }

    /// The command `parts.clear`: takes the part off the selected devices.
    pub(in crate::app) fn clear_selected_parts(&mut self) {
        let selection = self.selection();
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let devices: Vec<DeviceId> = selected_devices(project, &selection);
        if devices.is_empty() {
            self.message(Level::Info, "Select a device on the drawing first");
            return;
        }
        let Some(command) = clear_parts(project, &devices) else {
            self.message(Level::Info, "The selected devices have no part");
            return;
        };
        match self.execute(command) {
            Some(Ok(_)) => {
                self.parts_job_ok("remove");
                self.message(
                    Level::Info,
                    format!("Removed the part from {} selected", devices.len()),
                );
            }
            Some(Err(e)) => self.parts_job_failed(
                "remove",
                novo_flags::Severity::Red,
                "Parts not removed",
                e.to_string(),
            ),
            None => {}
        }
    }

    /// The command `parts.remove_unused`: deletes project parts nothing uses.
    pub(in crate::app) fn remove_unused_project_parts(&mut self) {
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let n = unused_parts(project).len();
        let Some(command) = remove_unused_parts(project) else {
            self.message(Level::Info, "No unused parts in this project");
            return;
        };
        match self.execute(command) {
            Some(Ok(_)) => {
                self.parts_job_ok("remove");
                self.message(Level::Info, format!("Removed {n} unused part(s)"));
            }
            Some(Err(e)) => self.parts_job_failed(
                "remove",
                novo_flags::Severity::Red,
                "Parts not removed",
                e.to_string(),
            ),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::gate1_tests::Drive;
    use novo_core::DeviceTag;
    use novo_parts::{CatalogPart, propose_parts};

    fn drive_with_devices() -> (tempfile::TempDir, Drive) {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, crate::app::Action::NewProject);
        d.frame();
        let doc = d.app.backend.document_mut().unwrap();
        doc.transact("Add", |tx| {
            tx.add_device(DeviceTag::parse("-K1").unwrap(), "Pump")?;
            tx.add_device(DeviceTag::parse("-K2").unwrap(), "Fan")
        })
        .unwrap();
        (dir, d)
    }

    fn contactor_catalog() -> Catalog {
        let mut c = Catalog::new();
        let mut p = CatalogPart::new("Acme", "C-1");
        p.letter_codes = vec!["K".into()];
        c.upsert(p);
        c
    }

    #[test]
    fn auto_assign_previews_then_applies_as_one_undo_step() {
        let (_dir, mut d) = drive_with_devices();
        d.app.start_auto_assign_with(&contactor_catalog());
        let preview = d.app.wb.parts_ui.auto_assign.as_ref().expect("a preview");
        assert_eq!(preview.rows.len(), 2);
        // Nothing is applied before Accept all.
        let project = d.app.backend.document().unwrap().project();
        assert!(project.devices().all(|dev| dev.parts.is_empty()));
        assert!(d.app.confirm_auto_assign());
        let project = d.app.backend.document().unwrap().project();
        assert!(project.devices().all(|dev| dev.parts.len() == 1));
        d.app.backend.document_mut().unwrap().undo().unwrap();
        let project = d.app.backend.document().unwrap().project();
        assert!(project.devices().all(|dev| dev.parts.is_empty()));
    }

    #[test]
    fn one_choice_serves_every_row_that_offers_the_same_parts() {
        let (_dir, mut d) = drive_with_devices();
        let mut catalog = contactor_catalog();
        let mut other = CatalogPart::new("Acme", "C-2");
        other.letter_codes = vec!["K".into()];
        catalog.upsert(other);
        d.app.start_auto_assign_with(&catalog);
        let preview = d.app.wb.parts_ui.auto_assign.as_mut().expect("a preview");
        assert_eq!(preview.rows.len(), 2);
        assert_eq!(preview.rows[0].alike, 1);
        // Nothing chosen yet: nothing to copy.
        assert_eq!(apply_to_alike(&mut preview.rows, 0), 0);
        preview.rows[0].chosen = Some(1);
        assert_eq!(apply_to_alike(&mut preview.rows, 0), 1);
        assert_eq!(preview.rows[1].chosen, Some(1));
        // Already the same: nothing more to set.
        assert_eq!(apply_to_alike(&mut preview.rows, 0), 0);
        assert_eq!(preview.chosen_count(), 2);
    }

    #[test]
    fn a_skipped_row_is_left_alone_and_a_chosen_part_is_taken() {
        let (_dir, mut d) = drive_with_devices();
        let mut catalog = contactor_catalog();
        let mut other = CatalogPart::new("Acme", "C-2");
        other.letter_codes = vec!["K".into()];
        catalog.upsert(other);
        d.app.start_auto_assign_with(&catalog);
        let preview = d.app.wb.parts_ui.auto_assign.as_mut().expect("a preview");
        // Two letter-only parts fit each contactor: nothing is ticked.
        assert_eq!(preview.chosen_count(), 0);
        assert_eq!(preview.rows[0].options.len(), 2);
        // The dialog says why, instead of leaving the tick blank without a word.
        assert!(several_sure(&preview.rows[0]));
        // The person picks the second part for -K1 and skips -K2.
        preview.rows[0].chosen = Some(1);
        assert!(d.app.confirm_auto_assign());
        let project = d.app.backend.document().unwrap().project();
        let part_of = |tag: &str| {
            let dev = project
                .devices()
                .find(|x| x.tag.to_string() == tag)
                .unwrap();
            dev.parts
                .first()
                .map(|p| project.part(*p).unwrap().order_number.clone())
        };
        assert_eq!(part_of("-K1").as_deref(), Some("C-2"));
        assert_eq!(part_of("-K2"), None);
    }

    #[test]
    fn a_catalog_with_nothing_of_the_right_kind_says_so_and_changes_nothing() {
        use novo_core::{Pin, Placement, Point, SymbolRole};
        let (_dir, mut d) = drive_with_devices();
        let page = d
            .app
            .backend
            .document()
            .unwrap()
            .project()
            .pages()
            .next()
            .unwrap()
            .id;
        d.app
            .backend
            .document_mut()
            .unwrap()
            .transact("Drive", |tx| {
                let t1 = tx.add_device(DeviceTag::parse("-T1").unwrap(), "")?;
                tx.place_symbol(
                    page,
                    "iec/drives/frequency_converter",
                    Placement::at(Point::new(100.0, 100.0)),
                    vec![Pin::new("1", 0.0, 0.0)],
                    SymbolRole::Device {
                        device: t1,
                        main: true,
                    },
                )
            })
            .unwrap();
        // Only a power supply, which also carries the letter T.
        let mut catalog = Catalog::new();
        let mut psu = CatalogPart::new("Acme", "PSU-24");
        psu.letter_codes = vec!["T".into()];
        psu.description = "Power supply 24 V DC, 5 A".into();
        catalog.upsert(psu);
        d.app.start_auto_assign_with(&catalog);
        // The dialog opens with no rows and names the devices that fit nothing.
        let preview = d
            .app
            .wb
            .parts_ui
            .auto_assign
            .as_ref()
            .expect("the dialog explains");
        assert!(preview.rows.is_empty());
        assert!(
            preview.none.iter().any(|t| t == "-T1"),
            "{:?}",
            preview.none
        );
        let project = d.app.backend.document().unwrap().project();
        assert!(project.devices().all(|dev| dev.parts.is_empty()));
    }

    #[test]
    fn escape_closes_the_parts_window() {
        let (_dir, mut d) = drive_with_devices();
        d.app.open_parts_browser();
        d.frame();
        d.frame();
        assert!(d.app.wb.parts_ui.window.is_some());
        d.key(egui::Key::Escape, egui::Modifiers::NONE);
        d.frame();
        assert!(
            d.app.wb.parts_ui.window.is_none(),
            "Esc closes the Parts window"
        );
    }

    #[test]
    fn library_parts_opens_and_closes_the_window() {
        let (_dir, mut d) = drive_with_devices();
        d.app.wb.queued.push("parts.browser");
        d.frame();
        assert!(d.app.wb.parts_ui.window.is_some());
        d.app.wb.queued.push("parts.browser");
        d.frame();
        assert!(d.app.wb.parts_ui.window.is_none());
    }

    #[test]
    fn use_for_selected_device_is_not_primary_without_a_selection() {
        let (_dir, mut d) = drive_with_devices();
        d.app.open_parts_browser();
        d.frame();
        d.frame();
        assert!(!d.app.wb.parts_ui.window.as_ref().unwrap().device_selected);
    }

    #[test]
    fn proposals_always_have_candidates() {
        let (_dir, d) = drive_with_devices();
        let project = d.app.backend.document().unwrap().project();
        for p in propose_parts(&contactor_catalog(), project, None) {
            assert!(!p.candidates.is_empty());
        }
        assert!(propose_parts(&Catalog::new(), project, None).is_empty());
    }

    #[test]
    fn a_copied_catalog_file_never_overwrites_one_in_the_inbox() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.csv"), "x").unwrap();
        let next = free_name(dir.path(), std::ffi::OsStr::new("a.csv"));
        assert_eq!(next, dir.path().join("a (2).csv"));
        std::fs::write(&next, "y").unwrap();
        assert_eq!(
            free_name(dir.path(), std::ffi::OsStr::new("a.csv")),
            dir.path().join("a (3).csv")
        );
    }

    #[test]
    fn a_second_new_part_with_the_same_key_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let mut win = crate::app::parts::PartsWindow::new(
            Catalog::new(),
            None,
            novo_parts::SourceTable::builtin(),
        );
        win.set_catalog_path_for_test(dir.path().join("parts.json"));
        let mut first = CatalogPart::new("Acme", "X-1");
        first.description = "first".into();
        win.add_user_part(first).unwrap();
        let mut second = CatalogPart::new("ACME", "x-1");
        second.description = "second".into();
        assert!(win.add_user_part(second).is_err());
        let saved = Catalog::load(&dir.path().join("parts.json")).unwrap();
        assert_eq!(saved.parts().len(), 1);
        assert_eq!(saved.parts()[0].description, "first");
    }

    #[test]
    fn the_commands_are_run_by_the_app() {
        for id in [
            "parts.import_folder",
            "parts.auto_assign",
            "parts.clear",
            "parts.remove_unused",
        ] {
            assert!(crate::app::workbench::app_runs(id), "{id}");
        }
    }

    #[test]
    fn remove_unused_and_clear_run_from_the_queue() {
        let (_dir, mut d) = drive_with_devices();
        d.app.start_auto_assign_with(&contactor_catalog());
        d.app.confirm_auto_assign();
        // Clearing with nothing selected only says so.
        d.app.wb.queued.push("parts.clear");
        d.frame();
        let project = d.app.backend.document().unwrap().project();
        assert!(project.devices().all(|dev| dev.parts.len() == 1));
        // Unassign through the engine command path, then remove the leftover.
        let ids: Vec<DeviceId> = project.devices().map(|dev| dev.id).collect();
        let cmd = clear_parts(project, &ids).unwrap();
        d.app.execute(cmd).unwrap().unwrap();
        assert_eq!(
            unused_parts(d.app.backend.document().unwrap().project()).len(),
            1
        );
        d.app.wb.queued.push("parts.remove_unused");
        d.frame();
        assert!(unused_parts(d.app.backend.document().unwrap().project()).is_empty());
        assert_eq!(
            d.app.backend.document().unwrap().project().parts().count(),
            0
        );
    }

    #[test]
    fn bulk_import_reads_a_folder_and_reports() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = dir.path().join("inbox");
        std::fs::create_dir_all(inbox.join("wago")).unwrap();
        std::fs::write(
            inbox.join("wago").join("parts.csv"),
            "order_number,description\n221-412,Splicing connector\n",
        )
        .unwrap();
        std::fs::write(inbox.join("wago").join("empty.csv"), "").unwrap();
        let catalog = dir.path().join("parts.json");
        let mut d = Drive::new(&dir.path().join("untitled"));
        assert!(d.app.bulk_import_from(&inbox, Some(&catalog)));
        let report = d.app.wb.parts_ui.bulk.as_ref().expect("a result is shown");
        assert!(report.text.contains("Total:"), "{}", report.text);
        assert!(catalog.exists());
    }
}
