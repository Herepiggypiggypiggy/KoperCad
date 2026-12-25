//! File > Import... > Import parts table: a CSV or Excel file with any
//! column layout becomes catalog parts in three steps the person can see:
//! the columns (what each one becomes, in which unit), the rows (what each
//! row turns into and what was left out and why), and Add.
//!
//! The engine is `novo_parts::{TableFile, Mapping, build_preview}`; this file
//! is the dialog. Nothing is written to the catalog before Add, and what the
//! file does not say stays unknown on the part (the Rows step counts it).

use std::path::{Path, PathBuf};

use eframe::egui;
use novo_parts::{
    Catalog, DataSource, DuplicateRule, ImportPreview, Mapping, RowStatus, SavedMappings, Severity,
    TableFile, Target, build_preview_with, guess_header_row, saved_mappings_path,
    user_catalog_path,
};
use novo_theme::widgets;

use crate::app::revisions::today;
use crate::app::{Level, NovoApp, projects_dir};

/// Rows listed in the Rows step; the rest are in the counts and the report.
const ROWS_SHOWN: usize = 300;

/// The open import, waiting for Add or Cancel.
pub(crate) struct PartsTableImport {
    pub(in crate::app) file: String,
    table: TableFile,
    sheet: usize,
    pub(in crate::app) mapping: Mapping,
    pub(in crate::app) preview: ImportPreview,
    existing: Catalog,
    /// The catalog file Add saves to; the user's catalog when `None`.
    catalog_path: Option<PathBuf>,
    saved: SavedMappings,
    saved_path: Option<PathBuf>,
    /// The mapping came from the person's saved mapping for this layout.
    from_saved: bool,
    remember: bool,
    /// 0: columns, 1: rows.
    tab: usize,
    only_checks: bool,
    today: String,
    /// Read once when the window opens, not on every refresh.
    aliases: novo_parts::MakerAliases,
}

fn existing_catalog(path: Option<&Path>) -> Catalog {
    path.map(Path::to_path_buf)
        .or_else(user_catalog_path)
        .filter(|p| p.exists())
        .and_then(|p| Catalog::load(&p).ok())
        .unwrap_or_default()
}

impl PartsTableImport {
    pub(crate) fn new(
        file: String,
        table: TableFile,
        existing: Catalog,
        catalog_path: Option<PathBuf>,
        saved_path: Option<PathBuf>,
        today: String,
    ) -> Self {
        let saved = saved_path
            .as_deref()
            .map(SavedMappings::load)
            .unwrap_or_default();
        let sheet = table.best_sheet();
        let mut me = PartsTableImport {
            file,
            mapping: Mapping::suggest(&table.sheets[sheet], 0),
            table,
            sheet,
            preview: ImportPreview::default(),
            existing,
            catalog_path,
            saved,
            saved_path,
            from_saved: false,
            remember: true,
            tab: 0,
            only_checks: false,
            today,
            aliases: novo_parts::MakerAliases::default_path()
                .map(|p| novo_parts::MakerAliases::load(&p))
                .unwrap_or_default(),
        };
        me.start_sheet();
        me
    }

    fn sheet(&self) -> &novo_parts::Sheet {
        &self.table.sheets[self.sheet]
    }

    /// Picks the header row and the first mapping for the current sheet:
    /// the person's saved mapping for these columns, else the suggestion.
    fn start_sheet(&mut self) {
        let header_row = guess_header_row(self.sheet());
        let headers = self
            .sheet()
            .rows
            .get(header_row)
            .cloned()
            .unwrap_or_default();
        let maker = self.mapping.default_manufacturer.clone();
        let saved = self
            .saved
            .find(&headers)
            .filter(|m| m.header_row == header_row);
        self.from_saved = saved.is_some();
        self.mapping = saved.unwrap_or_else(|| Mapping::suggest(self.sheet(), header_row));
        if self.mapping.default_manufacturer.is_empty() {
            self.mapping.default_manufacturer = maker;
        }
        self.refresh();
    }

    fn set_header_row(&mut self, row: usize) {
        let keep = (
            self.mapping.default_manufacturer.clone(),
            self.mapping.currency.clone(),
            self.mapping.origin,
            self.mapping.duplicates,
        );
        self.mapping = Mapping::suggest(self.sheet(), row);
        (
            self.mapping.default_manufacturer,
            self.mapping.currency,
            self.mapping.origin,
            self.mapping.duplicates,
        ) = keep;
        self.from_saved = false;
        self.refresh();
    }

    /// Reads every row again after any change to the mapping.
    pub(crate) fn refresh(&mut self) {
        self.preview = build_preview_with(
            self.sheet(),
            &self.mapping,
            &self.file,
            &self.today,
            &self.existing,
            &self.aliases,
        );
    }

    pub(crate) fn set_target(&mut self, column: usize, target: Target) {
        if let Some(c) = self.mapping.columns.get_mut(column) {
            c.target = target;
            c.unit.clear();
            c.why = "set by you".into();
        }
        self.refresh();
    }

    fn headers(&self) -> Vec<String> {
        self.sheet()
            .rows
            .get(self.mapping.header_row)
            .cloned()
            .unwrap_or_default()
    }

    /// First few values of a column, for the person to recognise it.
    fn samples(&self, column: usize) -> String {
        let values: Vec<&str> = self
            .sheet()
            .rows
            .iter()
            .skip(self.mapping.header_row + 1)
            .filter_map(|r| r.get(column))
            .map(String::as_str)
            .filter(|s| !s.is_empty())
            .take(3)
            .collect();
        let text = values.join("  \u{b7}  ");
        if text.chars().count() > 46 {
            format!("{}\u{2026}", text.chars().take(45).collect::<String>())
        } else {
            text
        }
    }
}

impl NovoApp {
    /// The command `parts.import_table`: asks for a CSV or Excel parts
    /// table and opens the mapping dialog.
    pub(in crate::app) fn import_parts_table(&mut self) {
        let mut dialog = crate::dialogs::FileDialog::new()
            .set_title("Parts table (CSV or Excel)")
            .add_filter("Parts table", &["csv", "tsv", "txt", "xlsx"]);
        if let Some(dir) = projects_dir().filter(|dir| dir.is_dir()) {
            dialog = dialog.set_directory(dir);
        }
        if let Some(path) = dialog.pick_file() {
            self.import_parts_table_from(&path, None, saved_mappings_path());
        }
    }

    /// Reads `path` and opens the dialog. `catalog_path` is the catalog file
    /// Add saves to (default: the user's catalog); `saved_path` holds the
    /// remembered mappings.
    pub(crate) fn import_parts_table_from(
        &mut self,
        path: &Path,
        catalog_path: Option<PathBuf>,
        saved_path: Option<PathBuf>,
    ) -> bool {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        // Refuse before reading: a huge file would take the app down.
        if std::fs::metadata(path).is_ok_and(|m| m.len() > novo_parts::MAX_FILE_BYTES) {
            self.parts_job_failed(
                "table",
                novo_flags::Severity::Red,
                "Parts table not read",
                novo_parts::too_large_file(&name).to_string(),
            );
            return false;
        }
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                self.parts_job_failed(
                    "table",
                    novo_flags::Severity::Red,
                    "Parts table not read",
                    format!("Could not read {name}: {}", novo_parts::plain_io_error(&e)),
                );
                return false;
            }
        };
        let table = match TableFile::read(&name, &bytes) {
            Ok(t) => t,
            Err(e) => {
                self.parts_job_failed(
                    "table",
                    novo_flags::Severity::Red,
                    "Parts table not read",
                    format!("{name}: {e}"),
                );
                return false;
            }
        };
        let existing = existing_catalog(catalog_path.as_deref());
        self.dismiss_toasts();
        self.parts_job_ok("table");
        self.wb.parts_ui.table = Some(PartsTableImport::new(
            name,
            table,
            existing,
            catalog_path,
            saved_path,
            today(),
        ));
        self.learn_file(
            crate::app::learn::files::FileWork::Read,
            "parts.import_table",
        );
        true
    }

    /// Adds the previewed parts to the catalog and saves it.
    pub(crate) fn confirm_parts_table(&mut self) -> bool {
        let Some(import) = self.wb.parts_ui.table.take() else {
            return false;
        };
        let Some(path) = import.catalog_path.clone().or_else(user_catalog_path) else {
            self.parts_job_failed(
                "table",
                novo_flags::Severity::Red,
                "Catalog not saved",
                "No profile folder to save the catalog in",
            );
            return false;
        };
        let mut catalog = existing_catalog(Some(&path));
        let added = import.preview.apply(&mut catalog);
        if let Err(e) = catalog.save(&path) {
            self.parts_job_failed(
                "table",
                novo_flags::Severity::Red,
                "Catalog not saved",
                format!("Could not save the catalog: {e}"),
            );
            return false;
        }
        self.parts_job_ok("table");
        // Best effort: the report next to the catalog, and the mapping for
        // the next file with these columns.
        let report = path.with_file_name("parts-table-import-report.txt");
        let _ = std::fs::write(&report, import.preview.render(&import.file));
        if import.remember
            && let Some(saved_path) = &import.saved_path
        {
            let mut saved = import.saved.clone();
            saved.remember(&import.headers(), &import.mapping);
            let _ = saved.save(saved_path);
        }
        let counts = import.preview.counts();
        self.message(
            Level::Info,
            format!(
                "Parts from {}: {added} added, {} updated, {} not imported{}",
                import.file,
                counts.changed,
                counts.skipped,
                if counts.repeated > 0 {
                    format!(
                        ", {} repeated {} not separate parts",
                        counts.repeated,
                        plural(counts.repeated, "row", "rows")
                    )
                } else {
                    String::new()
                }
            ),
        );
        if import.catalog_path.is_none()
            && let Some(win) = self.wb.parts_ui.window.as_mut()
            && let Ok(c) = Catalog::load_default()
        {
            win.set_catalog(c);
        }
        true
    }

    pub(in crate::app) fn parts_table_dialog(&mut self, ctx: &egui::Context) {
        let Some(import) = &mut self.wb.parts_ui.table else {
            return;
        };
        let screen = ctx.content_rect().size();
        let width = dialog_width(screen.x);
        let body_height = body_height(screen.y);
        let (mut go, mut cancel) = (false, false);
        let mut changed = false;
        let title = crate::app::panel::file_title("Import parts from", &import.file);
        let modal = crate::app::panel::modal(
            ctx,
            "parts_table_import",
            title,
            [width, body_height + CHROME],
            |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Say what each column is. Nothing is added until you choose Add; what the file does not say stays unknown.",
                );
                changed |= settings_ui(ui, import);
                ui.add_space(6.0);
                let mut tab = import.tab;
                widgets::tabs(ui, &mut tab, &["Columns", "Rows"]);
                import.tab = tab;
                ui.add_space(6.0);
                if import.tab == 0 {
                    changed |= columns_ui(ui, import, body_height);
                } else {
                    rows_ui(ui, import, body_height);
                }
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(4.0);
                go = footer_ui(ui, import, &mut cancel);
            },
        );
        if changed {
            import.refresh();
        }
        if go {
            self.confirm_parts_table();
        } else if cancel || modal.should_close() {
            self.wb.parts_ui.table = None;
        }
    }
}

/// How wide the import dialog is for a window `screen_x` points wide: roomy
/// on a big screen, never wider than the window on a small one (the content
/// scrolls sideways there instead of being cut off at both edges).
fn dialog_width(screen_x: f32) -> f32 {
    (screen_x - 80.0)
        .clamp(640.0, 1180.0)
        .min(screen_x - 48.0)
        .max(280.0)
}

/// What the dialog needs besides its table: the title, the hint, the settings,
/// the tabs, the notes above the rows and the Add row. The 1366x768 window
/// pushed the Add button out of sight when this was 280 and the table area 438 tall.
const CHROME: f32 = 380.0;

/// How tall the table area of the import dialog is for a window `screen_y`
/// points tall: the whole dialog (table plus [`CHROME`]) stays inside the
/// window, so Add and Cancel can be reached.
fn body_height(screen_y: f32) -> f32 {
    (screen_y - 470.0).clamp(150.0, 560.0)
}

/// Sheet, header row, maker, origin and currency. Returns whether the
/// preview must be read again.
fn settings_ui(ui: &mut egui::Ui, import: &mut PartsTableImport) -> bool {
    let mut changed = false;
    let mut new_sheet = None;
    let mut new_header = None;
    ui.horizontal_wrapped(|ui| {
        if import.table.sheets.len() > 1 {
            ui.label("Sheet");
            let name = |s: &novo_parts::Sheet, i: usize| {
                if s.name.is_empty() {
                    format!("Sheet {}", i + 1)
                } else {
                    s.name.clone()
                }
            };
            let sheets: Vec<String> = import
                .table
                .sheets
                .iter()
                .enumerate()
                .map(|(i, s)| name(s, i))
                .collect();
            let names: Vec<&str> = sheets.iter().map(String::as_str).collect();
            let mut at = import.sheet;
            if novo_theme::kit::dropdown(ui, "parts_table_sheet", &mut at, &names) {
                new_sheet = Some(at);
            }
            if import.sheet != 0 && import.sheet == import.table.best_sheet() {
                ui.weak("Started on the sheet with the order numbers");
            }
            ui.add_space(12.0);
        }
        ui.label("Headers are in row");
        let mut line = import.sheet().line_of(import.mapping.header_row);
        let lines: Vec<usize> = (0..import.sheet().rows.len())
            .map(|i| import.sheet().line_of(i))
            .collect();
        if novo_theme::kit::count_field(ui, &mut line, "", 1..=lines.last().copied().unwrap_or(1))
            .changed()
        {
            // The nearest kept row at or after the typed row number.
            let row = lines
                .iter()
                .position(|l| *l >= line)
                .unwrap_or(lines.len().saturating_sub(1));
            new_header = Some(row);
        }
        ui.add_space(12.0);
        ui.label("Maker for rows that name none");
        changed |= ui
            .add(
                egui::TextEdit::singleline(&mut import.mapping.default_manufacturer)
                    .desired_width(150.0)
                    .hint_text("maker of this file"),
            )
            .changed();
    });
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.label("This file is").on_hover_text(
            "Recorded on every imported value, so calculations can say where a number came from.",
        );
        let options = [
            (DataSource::MakerDatasheet, "Maker data"),
            (DataSource::Typed, "Typed by a person"),
            (DataSource::Estimated, "Estimates"),
            (DataSource::Unknown, "Not stated"),
        ];
        let mut index = options
            .iter()
            .position(|(s, _)| *s == import.mapping.origin)
            .unwrap_or(3);
        let labels: Vec<&str> = options.iter().map(|(_, l)| *l).collect();
        if widgets::segmented(ui, &mut index, &labels) {
            import.mapping.origin = options[index].0;
            changed = true;
        }
        if import.mapping.column_of(&Target::Price).is_some() {
            ui.add_space(12.0);
            ui.label("Price currency when a cell has none");
            changed |= ui
                .add(egui::TextEdit::singleline(&mut import.mapping.currency).desired_width(48.0))
                .changed();
        }
    });
    if let Some(i) = new_sheet {
        import.sheet = i;
        import.start_sheet();
    }
    if let Some(row) = new_header {
        import.set_header_row(row);
    }
    changed
}

fn columns_ui(ui: &mut egui::Ui, import: &mut PartsTableImport, height: f32) -> bool {
    let p = crate::theme::ui_palette();
    let mut changed = false;
    if import.from_saved {
        ui.colored_label(p.info, "Columns set from your saved mapping");
    }
    problems_flag(ui, &import.preview.problems);
    let samples: Vec<String> = (0..import.mapping.columns.len())
        .map(|i| import.samples(i))
        .collect();
    let mut pick: Option<(usize, Target)> = None;
    egui::ScrollArea::both()
        .id_salt("parts_table_columns")
        .max_height(height)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            egui::Grid::new("parts_table_columns_grid")
                .num_columns(5)
                .spacing([12.0, 6.0])
                .striped(true)
                .show(ui, |ui| {
                    for h in ["Column in the file", "First values", "Becomes", "Unit", "Why"] {
                        ui.label(egui::RichText::new(h).weak());
                    }
                    ui.end_row();
                    for (i, column) in import.mapping.columns.iter_mut().enumerate() {
                        let header = if column.header.trim().is_empty() {
                            format!("(column {})", i + 1)
                        } else {
                            column.header.clone()
                        };
                        ui.label(egui::RichText::new(header).strong());
                        ui.label(egui::RichText::new(&samples[i]).weak());
                        let mut targets = Target::choices();
                        let key = novo_parts::property_key(&column.header)
                            .unwrap_or_else(|| format!("column_{}", i + 1));
                        targets.push(Target::Custom(key));
                        let labels: Vec<String> = targets
                            .iter()
                            .map(|t| {
                                if matches!(t, Target::Custom(_)) {
                                    "Other data, kept as written".to_owned()
                                } else {
                                    t.label().to_owned()
                                }
                            })
                            .collect();
                        let texts: Vec<&str> = labels.iter().map(String::as_str).collect();
                        let mut at = targets
                            .iter()
                            .position(|t| *t == column.target)
                            .or_else(|| {
                                matches!(column.target, Target::Custom(_))
                                    .then_some(targets.len() - 1)
                            })
                            .unwrap_or(0);
                        if novo_theme::kit::dropdown_sized(
                            ui,
                            ("parts_table_target", i),
                            &mut at,
                            &texts,
                            230.0,
                        )
                        .1
                        {
                            pick = Some((i, targets[at].clone()));
                        }
                        let wants_unit = column
                            .target
                            .dim()
                            .is_some_and(|d| !novo_parts::stored_unit(d).is_empty());
                        ui.add_enabled_ui(wants_unit, |ui| {
                            let hint = column
                                .target
                                .dim()
                                .map(novo_parts::stored_unit)
                                .unwrap_or_default();
                            changed |= ui
                                .add(
                                    egui::TextEdit::singleline(&mut column.unit)
                                        .desired_width(52.0)
                                        .hint_text(hint),
                                )
                                .on_hover_text(
                                    "The unit of cells that carry none. Empty: the unit shown in grey is assumed.",
                                )
                                .changed();
                        });
                        ui.add(
                            egui::Label::new(egui::RichText::new(&column.why).weak().small())
                                .truncate(),
                        )
                        .on_hover_text(&column.why);
                        ui.end_row();
                    }
                });
        });
    if let Some((i, target)) = pick {
        import.set_target(i, target);
    }
    changed
}

fn rows_ui(ui: &mut egui::Ui, import: &mut PartsTableImport, height: f32) {
    let p = crate::theme::ui_palette();
    if !import.preview.problems.is_empty() {
        // The triangle sits above the column list as well; the rows wait for
        // a complete mapping.
        problems_flag(ui, &import.preview.problems);
        return;
    }
    // What the notes above the list take comes off the list's own height, so
    // the buttons below it stay on a small window.
    let notes_top = ui.cursor().top();
    if !import.preview.assumptions.is_empty() {
        let flag = crate::app::parts::flags::RowFlag::new(
            novo_flags::Severity::Yellow,
            "Assumed while reading",
            import.preview.assumptions.iter().cloned(),
        );
        ui.horizontal(|ui| {
            crate::app::parts::flags::inline(ui, &flag);
            ui.label("Assumed while reading");
        });
    }
    repeated_ui(ui, import);
    let height = (height - (ui.cursor().top() - notes_top)).max(90.0);
    let has_date = import.mapping.column_of(&Target::PriceDate).is_some();
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("What the file tells").weak());
        for c in &import.preview.coverage {
            let price_note = c.label == "Price";
            let color = if c.have == 0 {
                p.text_tertiary
            } else {
                p.text_secondary
            };
            ui.colored_label(color, format!("{} {}/{}", c.label, c.have, c.total))
                .on_hover_text(if price_note && has_date {
                    "Prices are list prices as in the file, dated with the price list date column (a cell without a readable date gets the day of the import)."
                } else if price_note {
                    "Prices are list prices as in the file. Their date is the day of the import, not the date of the price list; map a date column to use the list's own date."
                } else if c.have == c.total {
                    "Every imported part has this."
                } else {
                    "Parts without it stay unknown: nothing is filled in."
                });
        }
    });
    ui.checkbox(&mut import.only_checks, "Only rows with something to check");
    ui.add_space(2.0);
    const WIDTHS: [f32; 4] = [46.0, 112.0, 140.0, 160.0];
    // The conductor sizes the import will store, in mm² (an AWG or kcmil size is converted).
    let show_conductor = [Target::WireMin, Target::WireMax, Target::WireRange]
        .iter()
        .any(|t| import.mapping.column_of(t).is_some());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (w, h) in WIDTHS
            .iter()
            .zip(["Row", "Result", "Maker", "Order number"])
        {
            cell(ui, *w, egui::RichText::new(h).weak());
        }
        if show_conductor {
            cell(
                ui,
                CONDUCTOR_WIDTH,
                egui::RichText::new("Conductor mm²").weak(),
            );
        }
        ui.label(egui::RichText::new("Description").weak());
    });
    egui::ScrollArea::both()
        .id_salt("parts_table_rows")
        .max_height(height)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            let mut shown = 0;
            for row in &import.preview.rows {
                if import.only_checks && row.issues.is_empty() {
                    continue;
                }
                if shown >= ROWS_SHOWN {
                    break;
                }
                shown += 1;
                let (text, status_flag) = match row.status {
                    RowStatus::New => ("New", None),
                    RowStatus::Changed => (
                        "Replaces entry",
                        Some((Severity::Warning, "Replaces entry")),
                    ),
                    RowStatus::Unchanged => ("Already there", None),
                    // A row a repeated-number rule left out is a choice, not an error.
                    RowStatus::Skipped if row.worst() < Some(Severity::Error) => {
                        ("Repeated", Some((Severity::Warning, "Repeated")))
                    }
                    RowStatus::Skipped => ("Not imported", Some((Severity::Error, "Not imported"))),
                };
                let flag = row_flag(row, status_flag);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    crate::app::parts::flags::slot(ui, flag.as_ref());
                    cell(
                        ui,
                        WIDTHS[0] - 20.0,
                        egui::RichText::new(row.line.to_string()),
                    );
                    cell(ui, WIDTHS[1], egui::RichText::new(text));
                    cell(ui, WIDTHS[2], egui::RichText::new(&row.manufacturer));
                    cell(ui, WIDTHS[3], egui::RichText::new(&row.order_number));
                    if show_conductor {
                        let text = row
                            .part
                            .and_then(|i| import.preview.parts.get(i))
                            .map(conductor_text)
                            .unwrap_or_default();
                        cell(ui, CONDUCTOR_WIDTH, egui::RichText::new(text));
                    }
                    ui.add(egui::Label::new(&row.description).truncate());
                });
                ui.add_space(2.0);
            }
            let total = import.preview.rows.len();
            if total > ROWS_SHOWN && !import.only_checks {
                crate::app::window_help::add(
                    ui.ctx(),
                    "The report saved with the catalog has every finding.",
                );
                ui.weak(format!(
                    "{} more {} not listed",
                    total - ROWS_SHOWN,
                    plural(total - ROWS_SHOWN, "row", "rows")
                ));
            }
        });
}

/// Width of the "Conductor mm²" column of the Rows tab.
const CONDUCTOR_WIDTH: f32 = 150.0;

/// The conductor range the part will be stored with: `0.326 ... 5.261`, `up to 107.219`, or
/// nothing when the row has none.
fn conductor_text(part: &novo_parts::CatalogPart) -> String {
    let get = |key: &str| match part.data.get(key) {
        Some(novo_core::Value::Float(f)) => Some(*f),
        Some(novo_core::Value::Int(i)) => Some(*i as f64),
        _ => None,
    };
    let fmt = |v: f64| {
        let t = format!("{v:.3}");
        t.trim_end_matches('0').trim_end_matches('.').to_owned()
    };
    match (get("wire_min_mm2"), get("wire_max_mm2")) {
        (Some(lo), Some(hi)) => format!("{} ... {}", fmt(lo), fmt(hi)),
        (None, Some(hi)) => format!("up to {}", fmt(hi)),
        (Some(lo), None) => format!("from {}", fmt(lo)),
        (None, None) => String::new(),
    }
}

/// The columns could not be mapped: one red triangle, each reason a line of
/// its popover.
fn problems_flag(ui: &mut egui::Ui, problems: &[String]) {
    if problems.is_empty() {
        return;
    }
    let flag = crate::app::parts::flags::RowFlag::new(
        novo_flags::Severity::Red,
        "Columns cannot be read",
        problems.iter().cloned(),
    );
    ui.horizontal(|ui| {
        crate::app::parts::flags::inline(ui, &flag);
        ui.label("Columns cannot be read");
    });
}

/// The leading triangle of a preview row: the worst finding (or the status
/// when it is worse), with every finding as a line of the popover, each
/// starting with its column. Notes alone are not a flag.
fn row_flag(
    row: &novo_parts::PreviewRow,
    status: Option<(Severity, &str)>,
) -> Option<crate::app::parts::flags::RowFlag> {
    use crate::app::parts::flags::{RowFlag, from_parts_severity};
    let worst = row
        .issues
        .iter()
        .map(|i| i.severity)
        .chain(status.map(|(s, _)| s))
        .max()
        .and_then(from_parts_severity)?;
    let title = status.map_or("Check this row", |(_, t)| t).to_owned();
    let lines = row.issues.iter().map(|i| {
        if i.column.is_empty() {
            i.message.clone()
        } else {
            format!("{}: {}", i.column, i.message)
        }
    });
    Some(RowFlag::new(worst, title, lines))
}

/// Order numbers that appear in more than one row: how many, which rows, and
/// the choice of what the catalog gets. Nothing is dropped in silence.
fn repeated_ui(ui: &mut egui::Ui, import: &mut PartsTableImport) {
    if import.preview.repeated.is_empty() {
        return;
    }
    let rows: usize = import.preview.repeated.iter().map(|r| r.lines.len()).sum();
    let n = import.preview.repeated.len();
    let flag = crate::app::parts::flags::RowFlag::new(
        novo_flags::Severity::Yellow,
        "Repeated order numbers",
        [format!(
            "{n} {} more than one row ({rows} rows). The catalog keeps one entry per maker and order number: choose what it gets.",
            if n == 1 {
                "order number appears in"
            } else {
                "order numbers appear in"
            }
        )],
    );
    ui.horizontal(|ui| {
        crate::app::parts::flags::inline(ui, &flag);
        ui.label(format!("{n} repeated, {rows} rows"));
    });
    let labels = [
        "Last row",
        "First row",
        "First row, gaps filled from the others",
    ];
    let mut index = DuplicateRule::ALL
        .iter()
        .position(|r| *r == import.mapping.duplicates)
        .unwrap_or(0);
    ui.horizontal_wrapped(|ui| {
        if widgets::segmented(ui, &mut index, &labels) {
            import.mapping.duplicates = DuplicateRule::ALL[index];
            import.refresh();
        }
    });
    let shown = 4;
    for r in import.preview.repeated.iter().take(shown) {
        ui.label(
            egui::RichText::new(format!(
                "{} {} is in {}; row {} is used",
                r.manufacturer,
                r.order_number,
                novo_parts::rows_text(&r.lines),
                r.used
            ))
            .small(),
        );
    }
    if import.preview.repeated.len() > shown {
        ui.weak(format!(
            "and {} more",
            import.preview.repeated.len() - shown
        ));
    }
    ui.add_space(4.0);
}

fn plural(n: usize, one: &'static str, many: &'static str) -> &'static str {
    if n == 1 { one } else { many }
}

/// One fixed-width, left-aligned, truncated cell of a row.
fn cell(ui: &mut egui::Ui, width: f32, text: egui::RichText) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, ui.spacing().interact_size.y),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_width(width);
            ui.add(egui::Label::new(text).truncate());
        },
    );
}

/// Summary, remember and the two buttons. Returns whether Add was pressed.
fn footer_ui(ui: &mut egui::Ui, import: &mut PartsTableImport, cancel: &mut bool) -> bool {
    let counts = import.preview.counts();
    let mut go = false;
    if import.preview.problems.is_empty() {
        let text = format!(
            "{} {}: {}{}",
            import.preview.rows.len(),
            plural(import.preview.rows.len(), "row", "rows"),
            import.preview.summary(),
            if counts.warned > 0 {
                format!(", {} with warnings", counts.warned)
            } else {
                String::new()
            }
        );
        ui.horizontal(|ui| {
            if counts.skipped + counts.warned + counts.repeated > 0 {
                crate::app::parts::flags::inline(
                    ui,
                    &crate::app::parts::flags::RowFlag::new(
                        novo_flags::Severity::Yellow,
                        "Rows to check",
                        [text.clone()],
                    ),
                );
            }
            ui.label(text).on_hover_text(
                "Not imported: rows that cannot be a part (no order number, no maker, a mangled order number). \
                 Repeated: rows of an order number that appears more than once, left out by the rule chosen in the Rows step. \
                 The Rows step says why for every row.",
            );
        });
    } else {
        crate::app::parts::flags::labelled(
            ui,
            novo_flags::Severity::Red,
            "Columns need a change",
            ["The columns need a change before anything can be added.".to_owned()],
        );
    }
    ui.horizontal(|ui| {
        let n = counts.new + counts.changed;
        ui.add_enabled_ui(import.preview.can_import(), |ui| {
            go = widgets::primary_button(
                ui,
                &match n {
                    1 => "Add 1 part to the catalog".to_owned(),
                    n => format!("Add {n} parts to the catalog"),
                },
            )
            .clicked();
        });
        *cancel = ui.button("Cancel").clicked();
        ui.checkbox(&mut import.remember, "Remember these columns");
    });
    go
}

#[cfg(test)]
mod width_tests {
    use super::{CHROME, body_height, dialog_width};

    #[test]
    fn the_dialog_fits_the_window_it_opens_in() {
        // The hardware test opened it in a 700 point wide window and saw it
        // cut off at both edges.
        for screen in [320.0, 420.0, 640.0, 700.0, 1024.0, 1366.0, 1920.0] {
            let w = dialog_width(screen);
            assert!(w <= screen - 48.0 || w <= 280.0, "{screen}: {w}");
        }
        assert_eq!(dialog_width(1920.0), 1180.0);
        assert_eq!(dialog_width(1366.0), 1180.0);
    }

    #[test]
    fn the_dialog_keeps_its_add_button_inside_a_768_point_window() {
        for screen in [600.0, 700.0, 768.0, 900.0, 1080.0] {
            let h = body_height(screen) + CHROME;
            assert!(h <= screen - 60.0, "{screen}: the dialog is {h} tall");
        }
        assert_eq!(body_height(1080.0), 560.0);
    }
}
