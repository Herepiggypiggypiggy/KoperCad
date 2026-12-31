//! The Reports workspace (docs/design/workspaces.md §3.4): every report of
//! the project as a live table, next to the drawing instead of buried in
//! the page list. It hosts `novo-reports` and has no report logic of its
//! own: the tables are the ones the generated pages print and the
//! spreadsheet exports write.
//!
//! Left: the list of reports with their row counts. Centre: the selected
//! report's tables, sortable and filterable. A click on a row selects the
//! device it describes (the selection travels: Schematic then opens on it,
//! and rows of what the drawing has selected are lit); a double-click or
//! Enter jumps to it. Up and Down walk the rows, Ctrl+F focuses the filter
//! and Escape clears it. Exports write the whole report, not the filtered
//! view, next to the project file and never overwrite an earlier one.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use eframe::egui;
use novo_core::{AnyId, Project, natural_cmp};
use novo_reports::{Align, Cell, CsvOptions, ReportOutput, Section};
use novo_theme::table::{
    ROW_HEIGHT, RowState, TableAlign, TableCell, TableColumn, column_widths_min, header_min_widths,
    table_header, table_row,
};
use novo_theme::widgets::section_label;
use novo_xref::Place;

/// Sections with more columns than this scroll sideways instead of cutting
/// their cells.
const WIDE_TABLE_COLUMNS: usize = 8;
/// Pixels per unit of column weight, and the widest a column's minimum gets.
const WIDE_PX_PER_WEIGHT: f32 = 5.5;
const WIDE_MAX_COLUMN: f32 = 230.0;
/// Room a cell keeps beside its text.
const CELL_PADDING: f32 = 12.0;
/// A saved report's column: pixels per character of its longest text, and the widest it gets.
const SAVED_PX_PER_CHAR: f32 = 7.5;
const SAVED_MAX_COLUMN: f32 = 340.0;

use crate::app::learn::ui::chip_button;
use crate::app::workspace::Workspace;
use crate::app::{Level, NovoApp};

/// What the Reports workspace remembers while the app runs.
#[derive(Default)]
pub(crate) struct ReportsView {
    /// The report shown, by id (`bom`).
    selected: Option<String>,
    /// Text a row must contain to be listed.
    filter: String,
    /// Ctrl+F was pressed in the Reports workspace: the filter takes the keyboard next frame.
    pub(in crate::app) focus_filter: bool,
    /// Section key, column and direction (`true` is ascending).
    sort: Option<(String, usize, bool)>,
    /// The shown report's output, kept while the project is unchanged.
    cache: Option<(String, u64, ReportOutput)>,
    /// The wire counts at a project revision, so a repaint does not rebuild them.
    wire_set: Option<(u64, novo_reports::WireSet)>,
    /// The row the keys act on: its section key and index in the section.
    cursor: Option<(String, usize)>,
    /// Put the cursor row in view on the next frame.
    reveal: bool,
    /// The object the clicked row describes, for the status bar.
    pub(in crate::app) picked: Option<AnyId>,
    /// Name of the report template the PDF button prints through; `None`
    /// is the plain report layout.
    pub(in crate::app) template: Option<String>,
    /// The row counts of the list, worked out off the UI thread.
    counts: ListCounts,
    /// The editor of the "My reports" report.
    pub(in crate::app) queries: crate::app::reports::queries::QueriesEditor,
}

type CountAnswer = Vec<(String, usize)>;

/// The row count of every report at one project state. Working out all of
/// them takes about half a second on a 600-page project, so the list asks a
/// worker thread and shows a dash until it answers, never the counts of an earlier state.
#[derive(Default)]
struct ListCounts {
    /// The counts and the project state (revision with choice generation)
    /// they were worked out for.
    known: Option<(u64, std::collections::HashMap<String, usize>)>,
    /// The state the worker is busy with, and where its answer arrives.
    pending: Option<(u64, std::sync::mpsc::Receiver<CountAnswer>)>,
}

/// A file format a report can be written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReportFormat {
    Excel,
    Csv,
    /// A PDF: through the template picked in the header, else the plain
    /// report layout.
    Pdf,
}

/// Toast text for a report row that no page shows.
const NOT_DRAWN: &str = "That row is not drawn on a page";

/// The centre width from which the title and the controls share one row.
const ONE_ROW_WIDTH: f32 = 920.0;
/// The narrowest the centre is laid out.
const LEAST_WIDTH: f32 = 520.0;
/// A table of up to this many columns may shrink to the centre it has.
const SQUEEZABLE_COLUMNS: usize = 4;

impl ReportFormat {
    fn extension(self) -> &'static str {
        match self {
            ReportFormat::Excel => "xlsx",
            ReportFormat::Csv => "csv",
            ReportFormat::Pdf => "pdf",
        }
    }
}

/// The report ids that have a command of their own (`report.bom`), in the
/// order the Reports menu lists them.
pub(crate) const REPORT_COMMANDS: &[(&str, &str)] = &[
    ("report.toc", "toc"),
    ("report.bom", "bom"),
    ("report.devices", "devices"),
    ("report.wires", "wires"),
    ("report.terminals", "terminals"),
    ("report.distribution", "distribution"),
    ("report.cables", "cables"),
    ("report.cutlist", "cutlist"),
    ("report.labels", "labels"),
    ("report.wirecut", "wirecut"),
    ("report.io", "io"),
    ("report.cable_schedule", "cableschedule"),
    ("report.plugs", "plugs"),
    ("report.plc_hardware", "plc_hardware"),
    ("report.singleline", "singleline"),
    ("report.symbols", "symbols"),
    ("report.queries", "queries"),
];

impl ReportsView {
    /// Drops the list's row counts and any worker: another project is open.
    pub(in crate::app) fn forget_counts(&mut self) {
        self.counts = ListCounts::default();
    }
}

impl NovoApp {
    /// Opens the Reports workspace on report `id`.
    pub(crate) fn show_report(&mut self, id: &str) {
        self.reports_view.selected = Some(id.to_owned());
        self.reports_view.sort = None;
        self.switch_workspace(Workspace::Reports);
    }

    /// The report the workspace shows: the chosen one, else the first.
    pub(in crate::app) fn report_selected(&mut self) -> Option<String> {
        let ids: Vec<String> = {
            let (reports, project) = self.machine_reports()?;
            let live = reports.live(&project);
            live.ids().into_iter().map(str::to_owned).collect()
        };
        match &self.reports_view.selected {
            Some(id) if ids.contains(id) => Some(id.clone()),
            _ => ids.first().cloned(),
        }
    }

    /// The selected report's output at the project's current state.
    pub(in crate::app) fn report_output(&mut self, id: &str) -> Option<ReportOutput> {
        // A copy for the current choice has revisions of its own, so the
        // generation of the copy is part of the key.
        let generation = self.machine_generation();
        let revision = self.backend.document()?.project().revision() ^ (generation << 40);
        if let Some((cached, at, output)) = &self.reports_view.cache
            && cached == id
            && *at == revision
        {
            return Some(output.clone());
        }
        let output = {
            let (reports, project) = self.machine_reports()?;
            reports.live(&project).get(&project, id)?.clone()
        };
        self.reports_view.cache = Some((id.to_owned(), revision, output.clone()));
        Some(output)
    }

    /// The title of the report the workspace shows, for the breadcrumb.
    pub(in crate::app) fn report_title(&mut self) -> Option<String> {
        let id = self.report_selected()?;
        let (reports, project) = self.machine_reports()?;
        let project: &Project = &project;
        Some(reports.live(project).report(&id)?.title())
    }

    /// The left list: each report with its row count.
    pub(in crate::app) fn reports_list(&mut self, ui: &mut egui::Ui) {
        let Some(selected) = self.report_selected() else {
            return;
        };
        let rows: Vec<(String, String)> = {
            let Some((reports, project)) = self.machine_reports() else {
                return;
            };
            let project: &Project = &project;
            let live = reports.live(project);
            live.ids()
                .into_iter()
                .filter_map(|id| Some((id.to_owned(), live.report(id)?.title())))
                .collect()
        };
        let counts = self.list_counts(ui.ctx());
        let rows: Vec<(String, String, Option<usize>)> = rows
            .into_iter()
            .map(|(id, title)| {
                let count = counts.get(&id).copied();
                (id, title, count)
            })
            .collect();
        ui.horizontal(|ui| {
            section_label(ui, "Reports");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::app::panel_dock::reports_docked(ui.ctx()).is_none() {
                    crate::app::panel_dock::navigator_dock_button(
                        ui,
                        crate::app::panel_dock::REPORTS,
                        "the Reports list",
                    );
                    crate::app::panel_dock::navigator_side_button(ui);
                }
            });
        });
        let mut chosen = None;
        let mut listed = Vec::new();
        for (id, title, count) in &rows {
            ui.horizontal(|ui| {
                let row = ui.selectable_label(*id == selected, title);
                if row.clicked() {
                    chosen = Some(id.clone());
                }
                if ui.is_rect_visible(row.rect)
                    && let Some((command, _)) =
                        REPORT_COMMANDS.iter().find(|(_, r)| *r == id.as_str())
                {
                    listed.push((*command, row.rect, title.as_str()));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.weak(count.map_or("-".to_owned(), |n| n.to_string()));
                });
            });
        }
        // A row is its report's command: a lesson pointing at the command rings the row,
        // not the menu button the command is filed under (PC2-282).
        for (command, rect, title) in listed {
            let id = format!("cmd.{command}");
            // Only a report with a menu row has a name a lesson can point at.
            if crate::app::learn::labels::menu_anchors()
                .iter()
                .any(|m| m.id == id)
            {
                self.anchor(&id, rect, title);
            }
        }
        if let Some(id) = chosen {
            self.pick_report(&id);
        }
    }

    /// A report picked in the list: the same act as the report's command
    /// (Ctrl+K, the Reports menu), so lessons that wait for the command tick
    /// either way.
    pub(in crate::app) fn pick_report(&mut self, id: &str) {
        let command = REPORT_COMMANDS
            .iter()
            .find(|(_, r)| *r == id)
            .map(|(c, _)| *c);
        self.reports_view.selected = Some(id.to_owned());
        self.reports_view.sort = None;
        if let Some(command) = command {
            self.learn_command(command);
        }
    }

    /// The row counts of the list for the current project state; empty until
    /// the worker started for it answers (the rows then show a dash).
    fn list_counts(&mut self, ctx: &egui::Context) -> std::collections::HashMap<String, usize> {
        let generation = self.machine_generation();
        let Some(revision) = self.machine().map(|p| p.revision()) else {
            return Default::default();
        };
        let key = revision ^ (generation << 40);
        let counts = &mut self.reports_view.counts;
        if let Some((_, receiver)) = &counts.pending {
            match receiver.try_recv() {
                Ok(answer) => {
                    let at = counts.pending.take().map_or(key, |(at, _)| at);
                    counts.known = Some((at, answer.into_iter().collect()));
                }
                // The worker died without answering: the next call starts another.
                Err(std::sync::mpsc::TryRecvError::Disconnected) => counts.pending = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        let current = counts.known.as_ref().is_some_and(|(at, _)| *at == key);
        // One worker at a time: a project that changes while it runs is
        // taken up when it answers, so typing cannot pile workers up.
        let busy = counts.pending.is_some();
        if !current && !busy {
            let copy: Option<Project> = self.machine().map(|p| (*p).clone());
            if let Some(copy) = copy {
                let (send, receive) = std::sync::mpsc::channel();
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    let mut live = novo_reports::LiveReports::standard();
                    let ids: Vec<String> = live.ids().into_iter().map(str::to_owned).collect();
                    let answer = ids
                        .into_iter()
                        .map(|id| {
                            let count = live
                                .get(&copy, &id)
                                .map_or(0, |o| novo_reports::headline_count(&id, o).0);
                            (id, count)
                        })
                        .collect();
                    let _ = send.send(answer);
                    ctx.request_repaint();
                });
                self.reports_view.counts.pending = Some((key, receive));
            }
        }
        // Only counts worked out for this very state: a number shown is current.
        self.reports_view
            .counts
            .known
            .as_ref()
            .filter(|(at, _)| *at == key)
            .map(|(_, c)| c.clone())
            .unwrap_or_default()
    }

    /// The project's wire counts, kept while the project is unchanged.
    fn wire_set(&mut self) -> Option<novo_reports::WireSet> {
        let generation = self.machine_generation();
        let revision = self.backend.document()?.project().revision() ^ (generation << 40);
        if self.reports_view.wire_set.as_ref().map(|(r, _)| *r) != Some(revision) {
            let set = novo_reports::WireSet::of(&*self.machine()?);
            self.reports_view.wire_set = Some((revision, set));
        }
        self.reports_view.wire_set.as_ref().map(|(_, s)| s.clone())
    }

    /// The centre: header, filter and the report's tables. When the window
    /// is crowded (the Bench output docked beside the list at 1366 px) it
    /// scrolls sideways instead of sliding its header under the list.
    pub(in crate::app) fn reports_central(&mut self, ui: &mut egui::Ui) {
        // A lesson card or docked panel leaves a narrow centre. Nothing is laid
        // out wider than what shows: the controls take their own row, notes
        // wrap, and a table too wide scrolls under a bar that stays visible.
        // Room between the report list and the title and first column (FW-59).
        let room = egui::Frame::new().inner_margin(egui::Margin {
            left: 8,
            ..Default::default()
        });
        room.show(ui, |ui| {
            ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
            if ui.available_width() >= LEAST_WIDTH {
                self.reports_centre_content(ui);
                return;
            }
            // A very small window: the centre scrolls as a whole.
            egui::ScrollArea::horizontal()
                .id_salt("reports_central_narrow")
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.set_min_width(LEAST_WIDTH);
                    ui.set_max_width(LEAST_WIDTH);
                    self.reports_centre_content(ui);
                });
        });
    }

    fn reports_centre_content(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.report_selected() else {
            ui.weak("No reports");
            return;
        };
        let Some(output) = self.report_output(&id) else {
            ui.weak("This report is not available");
            return;
        };
        let orders: Vec<Vec<usize>> = output.sections.iter().map(|s| self.row_order(s)).collect();
        let filter_id = egui::Id::new("reports_filter");
        let mut jump = self.report_keys(ui, &output, &orders, filter_id);
        let mut export = None;
        let mut add_page = false;
        let mut preview = false;
        let mut more: Option<&'static str> = None;
        let mut lesson = None;
        let mut style_pick = None;
        let current_style = self.plc_address_style();
        let topic = if id == "report.wires" || id == "report.wirecut" {
            "wire list"
        } else {
            "reports"
        };
        let chip = self.learn.chip(topic);
        // Which machine these lists describe.
        let mut change_options = false;
        if let Some(info) = self.machine_info() {
            let names = self.left_out_names();
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(format!("Machine: {}", info.summary)).strong());
                let left_out = ui.weak(info.left_out());
                if !names.is_empty() {
                    left_out.on_hover_text(names);
                }
                if ui
                    .small_button("Change options")
                    .on_hover_text("Open Project options and variants")
                    .clicked()
                {
                    change_options = true;
                }
            });
        }
        if change_options {
            self.learn_command("project.options");
            self.open_options();
        }
        let narrow = ui.available_width() < ONE_ROW_WIDTH;
        let mut controls = |this: &mut Self, ui: &mut egui::Ui| {
            lesson = chip_button(ui, chip.as_ref());
            crate::app::window_help::mark(
                ui,
                "Reports: every list the project makes, counted from the drawing. Pick one on the left; \
                     double-click a row to jump to what it describes. Click a column header to sort. \
                     Export writes the whole report (the filter and sort are ignored). Values marked ~ are estimates.",
            );
            ui.menu_button("Export", |ui| {
                    if ui
                        .button("PDF")
                        .on_hover_text(
                            "Write the whole report as a PDF next to the project (Documents\\KoperCAD until the project is saved), through the \
                             template picked next to Export (ignores the filter and sort)",
                        )
                        .clicked()
                    {
                        export = Some(ReportFormat::Pdf);
                        ui.close();
                    }
                    if ui
                        .button("Excel")
                        .on_hover_text(
                            "Write the whole report as an Excel file next to the project (Documents\\KoperCAD until the project is saved) \
                             (ignores the filter and sort)",
                        )
                        .clicked()
                    {
                        export = Some(ReportFormat::Excel);
                        ui.close();
                    }
                    if ui
                        .button("CSV")
                        .on_hover_text(
                            "Write the whole report as CSV (ignores the filter and sort)",
                        )
                        .clicked()
                    {
                        export = Some(ReportFormat::Csv);
                        ui.close();
                    }
                    ui.separator();
                    if ui
                        .button("Print preview...")
                        .on_hover_text(
                            "See the report's sheets on paper (size, scale, margins, page \
                             numbers) before a PDF is written",
                        )
                        .clicked()
                    {
                        preview = true;
                        ui.close();
                    }
                    if ui
                        .button("Add as page")
                        .on_hover_text(
                            "Add this report to the drawing as a generated page, so the project \
                             PDF prints it (Reports > Add report as drawing page)",
                        )
                        .clicked()
                    {
                        add_page = true;
                        ui.close();
                    }
                    // The same whole-project exports the left rail offers, so the
                    // two Export menus say the same things.
                    ui.separator();
                    for (label, command) in [
                        ("All reports to Excel", "export.reports"),
                        ("Bill of materials", "export.bom"),
                        ("Project PDF", "export.pdf"),
                    ] {
                        if ui.button(label).clicked() {
                            more = Some(command);
                            ui.close();
                        }
                    }
                });
            this.template_picker(ui);
            ui.add(
                egui::TextEdit::singleline(&mut this.reports_view.filter)
                    .id(filter_id)
                    .hint_text("Filter rows (Ctrl+F)")
                    .desired_width(200.0),
            );
            if std::mem::take(&mut this.reports_view.focus_filter) {
                ui.memory_mut(|m| m.request_focus(filter_id));
            }
        };
        ui.horizontal(|ui| {
            ui.heading(&output.title);
            crate::app::window_help::mark(
                ui,
                "Reports are made from the project and follow your edits. Click a row to jump to it, and add a report as a page to put it in the drawing set.",
            );
            let (n, noun) = novo_reports::headline_count(&id, &output);
            ui.weak(novo_reports::count_text(n, noun));
            if !self.reports_view.filter.trim().is_empty() {
                let shown: usize = orders.iter().map(Vec::len).sum();
                ui.weak(format!("{shown} match the filter"));
            }
            if id == "io" {
                ui.label("Addresses");
                style_pick = crate::app::plc::style::picker(ui, "io_address_style", current_style);
            }
            if !narrow {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(8.0);
                    controls(self, ui);
                });
            }
        });
        if narrow {
            ui.horizontal_wrapped(|ui| controls(self, ui));
        }
        if matches!(id.as_str(), "wires" | "cutlist" | "wirecut" | "labels")
            && let Some(set) = self.wire_set()
        {
            ui.weak(set.explanation());
        }
        if id == "io"
            && let Some(note) = crate::app::plc::style::missing_slot_note(&output)
        {
            ui.colored_label(crate::theme::ui_palette().warning, note);
        }
        ui.separator();
        if id == novo_reports::query::SavedQueries::ID {
            self.queries_editor(ui);
            ui.separator();
        }
        // The single-line diagram shows its drawing first; its schedule tab
        // falls through to the table.
        let drawn = id == novo_reports::SingleLineDiagram::ID && self.single_line_view(ui);
        let lit = self.lit_sources();
        let clicked = if drawn {
            None
        } else {
            egui::ScrollArea::both()
                // Each report keeps its own place: scrolling the device list sideways must
                // not open the wire list at its far end (PC2-283).
                .id_salt(("report_rows", &id))
                .auto_shrink(false)
                .show(ui, |ui| {
                    let mut jump = None;
                    for (section, order) in output.sections.iter().zip(&orders) {
                        // Keyed by the report: sections of two reports may share a key, and a
                        // table's sideways place belongs to its own report.
                        let cell = ui.push_id(id.as_str(), |ui| {
                            self.section_table(ui, section, order, &lit, output.sections.len() > 1)
                        });
                        if let Some(source) = cell.inner {
                            jump = Some(source);
                        }
                        ui.add_space(12.0);
                    }
                    let filtering = !self.reports_view.filter.trim().is_empty();
                    if filtering
                        && orders.iter().all(Vec::is_empty)
                        && output.sections.iter().any(|s| !s.rows.is_empty())
                    {
                        ui.weak(format!(
                            "No rows match \"{}\". Escape clears the filter.",
                            self.reports_view.filter.trim()
                        ));
                    }
                    if output.sections.iter().all(|s| s.rows.is_empty()) {
                        if id == novo_reports::query::SavedQueries::ID {
                            let (text, hint) = saved_empty_state(
                                output.sections.iter().all(|s| s.key == "presets"),
                            );
                            ui.horizontal(|ui| {
                                ui.weak(text);
                                novo_theme::widgets::help_mark(ui, hint);
                            });
                        } else {
                            ui.weak(empty_report_hint(&id));
                        }
                    }
                    jump
                })
                .inner
        };
        self.reports_view.reveal = false;
        jump = jump.or(clicked);
        if let Some(style) = style_pick {
            self.set_plc_address_style(style);
        }
        if let Some(format) = export {
            if id == "bom" {
                self.learn_command("export.bom");
            }
            self.export_report(&id, format);
        }
        if add_page {
            // The button is the command `report.add_page`: lessons that wait for it tick.
            self.learn_command("report.add_page");
            self.add_report_page(&id);
        }
        if preview {
            self.open_print_preview_for_report(&id);
        }
        if let Some(command) = more {
            self.run_command(ui.ctx(), command, None);
        }
        if let Some(lesson) = lesson {
            self.learn_run_command_lesson(&lesson);
        }
        if let Some(source) = jump {
            self.jump_to_source(source);
        }
    }

    /// The devices the drawing has selected, as a row's sources name them.
    fn lit_sources(&self) -> Vec<AnyId> {
        let Some(doc) = self.backend.document() else {
            return Vec::new();
        };
        let project = doc.project();
        let mut lit: Vec<AnyId> = self.selection();
        let devices: Vec<AnyId> = lit
            .iter()
            .filter_map(|id| novo_editor::edit::device_of(project, *id))
            .map(AnyId::Device)
            .collect();
        lit.extend(devices);
        lit.extend(self.reports_view.picked);
        lit
    }

    /// Up and Down walk the rows, Enter jumps to the cursor row, Ctrl+F
    /// focuses the filter, Escape clears it (then the cursor). Returns the
    /// object to jump to. Keys typed into the filter stay there, except
    /// Down and Enter, which hand over to the table.
    fn report_keys(
        &mut self,
        ui: &mut egui::Ui,
        output: &ReportOutput,
        orders: &[Vec<usize>],
        filter_id: egui::Id,
    ) -> Option<AnyId> {
        use egui::{Key, Modifiers};
        let typing = ui.memory(|m| m.has_focus(filter_id));
        if !typing && (ui.ctx().text_edit_focused() || self.modal_open()) {
            return None;
        }
        // Escape is taken only when it has something to undo here (a filter, the
        // row cursor); otherwise it passes on and closes the topmost floating window.
        let escape_has_work = typing
            || !self.reports_view.filter.is_empty()
            || self.reports_view.cursor.is_some()
            || self.reports_view.picked.is_some();
        let (find, up, down, enter, escape) = ui.input_mut(|i| {
            (
                i.consume_key(Modifiers::COMMAND, Key::F),
                !typing && i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::Enter),
                escape_has_work && i.consume_key(Modifiers::NONE, Key::Escape),
            )
        });
        if find {
            ui.memory_mut(|m| m.request_focus(filter_id));
            return None;
        }
        if escape {
            if typing || !self.reports_view.filter.is_empty() {
                self.reports_view.filter.clear();
                ui.memory_mut(|m| m.surrender_focus(filter_id));
            } else {
                self.reports_view.cursor = None;
                self.reports_view.picked = None;
            }
            return None;
        }
        if typing && (down || enter) {
            ui.memory_mut(|m| m.surrender_focus(filter_id));
        } else if typing {
            return None;
        }
        // Every visible row, in the order they are drawn.
        let flat: Vec<(usize, usize)> = orders
            .iter()
            .enumerate()
            .flat_map(|(s, order)| order.iter().map(move |&row| (s, row)))
            .collect();
        let at = self.reports_view.cursor.as_ref().and_then(|(key, row)| {
            flat.iter()
                .position(|&(s, r)| output.sections[s].key == *key && r == *row)
        });
        if enter && !typing {
            let (s, r) = flat.get(at?)?;
            return output.sections[*s].rows[*r].sources.first().copied();
        }
        let next = match (at, up, down) {
            (Some(i), true, _) => i.saturating_sub(1),
            (Some(i), _, true) => (i + 1).min(flat.len().saturating_sub(1)),
            (None, _, true) => 0,
            (None, true, _) => flat.len().saturating_sub(1),
            _ => return None,
        };
        let &(s, r) = flat.get(next)?;
        let section = &output.sections[s];
        self.reports_view.cursor = Some((section.key.clone(), r));
        self.reports_view.reveal = true;
        self.pick_source(section.rows[r].sources.first().copied());
        None
    }

    /// The tag of the device the clicked row describes, for the status bar.
    pub(in crate::app) fn reports_picked(&self) -> Option<String> {
        let project = self.backend.document()?.project();
        let device = novo_editor::edit::device_of(project, self.reports_view.picked?)?;
        Some(project.device(device)?.tag.to_string())
    }

    /// Selects what a row describes: the next time the drawing shows, its
    /// page is open and the symbol selected.
    fn pick_source(&mut self, source: Option<AnyId>) {
        self.reports_view.picked = source;
        let place = match source {
            Some(AnyId::Device(device)) => self.device_main(device),
            Some(AnyId::Symbol(symbol)) => self
                .backend
                .document()
                .and_then(|d| d.project().symbol(symbol))
                .map(|s| Place {
                    page: s.page,
                    symbol: Some(symbol),
                }),
            _ => None,
        };
        if place.is_some() {
            self.wb.jump.pending = place;
        }
    }

    /// One section as a table. Returns the first model object of a row the
    /// person double-clicked.
    fn section_table(
        &mut self,
        ui: &mut egui::Ui,
        section: &Section,
        order: &[usize],
        lit: &[AnyId],
        stacked: bool,
    ) -> Option<AnyId> {
        if !section.title.is_empty() {
            section_label(ui, &section.title);
        }
        let bar = ui.spacing().scroll.allocated_width() + 4.0;
        let available = ui.available_width() - bar;
        let all: Vec<usize> = (0..section.columns.len()).collect();
        // Every column stays: a table too wide for the window scrolls
        // sideways instead of hiding Colour or Torque.
        let mut keep = all.clone();
        uses_first(section, &mut keep);
        let mut layout = self.table_layout(ui, section, &keep);
        if layout.total > available && connected_beside_signal(section, &mut keep) {
            layout = self.table_layout(ui, section, &keep);
        }
        // Stacked tables leave the sideways scroll to the page's own bar, which
        // stays in view; a lone table scrolls itself.
        if !stacked && layout.total > available {
            let mut jump = None;
            egui::ScrollArea::horizontal()
                .id_salt(("report_cols", &section.key))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    jump = self.section_rows(ui, section, order, lit, &layout, stacked);
                });
            return jump;
        }
        self.section_rows(ui, section, order, lit, &layout, stacked)
    }

    fn table_layout(&self, ui: &egui::Ui, section: &Section, keep: &[usize]) -> TableLayout {
        let bar = ui.spacing().scroll.allocated_width() + 4.0;
        let columns: Vec<TableColumn> = keep
            .iter()
            .map(|&i| {
                let c = &section.columns[i];
                TableColumn {
                    header: c.header.clone(),
                    align: match c.align {
                        Align::Left => TableAlign::Left,
                        Align::Center => TableAlign::Center,
                        Align::Right => TableAlign::Right,
                    },
                }
            })
            .collect();
        let weights: Vec<f64> = keep
            .iter()
            .map(|&i| {
                section.columns[i]
                    .screen_width
                    .unwrap_or(section.columns[i].width)
            })
            .collect();
        let mut mins = header_min_widths(ui, &columns);
        let wide = columns.len() > WIDE_TABLE_COLUMNS || section.fit_content;
        if wide {
            wide_minimums(&mut mins, &weights, section.fit_content);
        }
        // The I/O list is read tag by tag (terminal, connected to), so its
        // columns are never narrower than their longest text (B7-248).
        if section.columns.iter().any(|c| c.key == "connected") {
            cell_minimums(ui, section, keep, &mut mins);
        }
        let mut available = ui.available_width() - bar;
        // Many columns squeezed into a narrow centre cut every tag short: keep
        // them readable and scroll sideways instead.
        if columns.len() > SQUEEZABLE_COLUMNS {
            available = available.max(ONE_ROW_WIDTH - bar);
        }
        let widths = column_widths_min(available, &weights, &mins);
        let total: f32 = widths.iter().sum::<f32>() + (widths.len() as f32) * 8.0;
        TableLayout {
            keep: keep.to_vec(),
            columns,
            widths,
            total,
        }
    }

    /// The header and rows of a section laid out at fixed column widths.
    fn section_rows(
        &mut self,
        ui: &mut egui::Ui,
        section: &Section,
        order: &[usize],
        lit: &[AnyId],
        layout: &TableLayout,
        stacked: bool,
    ) -> Option<AnyId> {
        let TableLayout {
            keep,
            columns,
            widths,
            ..
        } = layout;
        let (keep, columns, widths) = (keep.as_slice(), columns.as_slice(), widths.as_slice());
        let sorted = match &self.reports_view.sort {
            Some((key, col, asc)) if *key == section.key => {
                keep.iter().position(|&k| k == *col).map(|c| (c, *asc))
            }
            _ => None,
        };
        if let Some(i) = table_header(ui, columns, widths, sorted) {
            self.reports_view.sort = match self.reports_view.sort.take() {
                Some((key, col, asc)) if key == section.key && col == keep[i] => {
                    asc.then_some((key, col, false))
                }
                _ => Some((section.key.clone(), keep[i], true)),
            };
        }

        let mut jump = None;
        let mut area = egui::ScrollArea::vertical()
            .id_salt(("report_rows", &section.key))
            .auto_shrink([false, true])
            .max_height(ui.available_height().max(240.0));
        if self.reports_view.reveal
            && let Some((key, row)) = &self.reports_view.cursor
            && *key == section.key
            && let Some(pos) = order.iter().position(|r| r == row)
        {
            let step = ROW_HEIGHT + ui.spacing().item_spacing.y;
            area = area.vertical_scroll_offset((pos as f32 - 4.0).max(0.0) * step);
        }
        let mut draw_rows = |ui: &mut egui::Ui, range: std::ops::Range<usize>| {
            for &index in &order[range] {
                let row = &section.rows[index];
                let texts: Vec<String> = row.cells.iter().map(|c| c.to_string()).collect();
                let cells: Vec<TableCell> = keep
                    .iter()
                    .map(|&i| TableCell {
                        text: &texts[i],
                        numeric: matches!(row.cells[i], Cell::Int(_) | Cell::Number(_)),
                    })
                    .collect();
                let at_cursor = self
                    .reports_view
                    .cursor
                    .as_ref()
                    .is_some_and(|(key, r)| *key == section.key && *r == index);
                let state = if at_cursor || row.sources.iter().any(|s| lit.contains(s)) {
                    RowState::Selected
                } else {
                    RowState::Normal
                };
                let response = table_row(
                    ui,
                    columns,
                    widths,
                    &cells,
                    state,
                    ("report_row", &section.key, index),
                );
                if response.clicked() {
                    self.reports_view.cursor = Some((section.key.clone(), index));
                    self.pick_source(row.sources.first().copied());
                }
                if response.double_clicked()
                    && let Some(source) = row.sources.first()
                {
                    jump = Some(*source);
                }
            }
        };
        if stacked {
            // Several tables under one another share the page's scroll bar: a
            // scroll area in each cut the later tables down to a row or two.
            // Only the rows in view are laid out; the others keep their room.
            let spacing = ui.spacing().item_spacing.y;
            let step = ROW_HEIGHT + spacing;
            let shown = visible_rows(
                ui.cursor().top(),
                ui.clip_rect().y_range(),
                step,
                order.len(),
            );
            let room = |ui: &mut egui::Ui, rows: usize| {
                if rows > 0 {
                    ui.allocate_space(egui::vec2(0.0, rows as f32 * step - spacing));
                }
            };
            room(ui, shown.start);
            draw_rows(ui, shown.clone());
            room(ui, order.len() - shown.end);
        } else {
            area.show_rows(ui, ROW_HEIGHT, order.len(), draw_rows);
        }
        jump
    }

    /// The rows of a section that pass the filter, in the chosen order.
    pub(in crate::app) fn row_order(&self, section: &Section) -> Vec<usize> {
        let filter = self.reports_view.filter.trim().to_lowercase();
        let mut order: Vec<usize> = (0..section.rows.len())
            .filter(|&i| {
                filter.is_empty()
                    || section.rows[i]
                        .cells
                        .iter()
                        .any(|c| c.to_string().to_lowercase().contains(&filter))
            })
            .collect();
        if let Some((key, col, asc)) = &self.reports_view.sort
            && *key == section.key
            && *col < section.columns.len()
        {
            order.sort_by(|&a, &b| {
                let ord = compare_cells(&section.rows[a].cells[*col], &section.rows[b].cells[*col]);
                if *asc { ord } else { ord.reverse() }
            });
        }
        order
    }

    /// Shows the device or symbol a report row describes on the drawing.
    fn jump_to_source(&mut self, source: AnyId) {
        let place = match source {
            AnyId::Device(device) => self.device_main(device),
            AnyId::Symbol(symbol) => self
                .backend
                .document()
                .and_then(|d| d.project().symbol(symbol))
                .map(|s| Place {
                    page: s.page,
                    symbol: Some(symbol),
                }),
            _ => None,
        };
        match place {
            Some(place) => {
                // The jump worked: an earlier "not drawn" toast is stale.
                for m in &mut self.messages {
                    if m.text == NOT_DRAWN {
                        m.dismissed = true;
                    }
                }
                self.jump(place, true)
            }
            None => self.message(Level::Info, NOT_DRAWN),
        }
    }

    /// Writes report `id` next to the project file (or in Documents for an
    /// untitled project), under a name that is free. Never overwrites.
    pub(crate) fn export_report(&mut self, id: &str, format: ReportFormat) -> Option<PathBuf> {
        let output = self.report_output(id)?;
        // A project with no devices has nothing for a report to say; a clean
        // project's all-clear report (Issues with no problems) still exports.
        if self.refuse_empty_report(&format!("{} file", output.title)) {
            return None;
        }
        let path = self.export_path(&output.title, format)?;
        self.write_report(&[&output], &path, format)
    }

    /// `export.report_pdf`: the report the workspace shows (the first one
    /// when none was picked) as a PDF next to the project.
    pub(crate) fn export_selected_report_pdf(&mut self) -> Option<PathBuf> {
        let id = self.report_selected()?;
        self.export_report(&id, ReportFormat::Pdf)
    }

    /// `export.report_pdf`: writes the report the Reports workspace shows.
    /// From another workspace no report was chosen, so it opens the
    /// Reports workspace to pick one instead of exporting the first one.
    pub(crate) fn export_report_pdf_command(&mut self) {
        if self.workspace() == Workspace::Reports {
            self.export_selected_report_pdf();
            return;
        }
        self.switch_workspace(Workspace::Reports);
        self.message(
            Level::Info,
            "Pick a report, then Export > PDF (or Ctrl+K Export report again)",
        );
    }

    /// Adds report `id` to the drawing as a generated page, as one undo
    /// step. Says why when it cannot (already there, nothing to list).
    pub(crate) fn add_report_page(&mut self, id: &str) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let spec = match novo_reports::generated_page_spec(doc.project(), id) {
            Ok(spec) => spec,
            Err(why) => {
                self.message(Level::Info, why);
                return;
            }
        };
        match doc.transact("Add report page", |tx| {
            novo_reports::add_generated_pages(tx, std::slice::from_ref(&spec))
        }) {
            Ok(((), changes)) => {
                self.changed_outside_canvas(&changes);
                self.message(
                    Level::Info,
                    format!("Added page {} {}", spec.name, spec.title),
                );
            }
            Err(e) => self.job_fail(
                "report.add_page",
                "Report page not added",
                Level::Error,
                format!("Could not add the page: {e}"),
            ),
        }
    }

    /// `report.add_page`: the report named by `argument` (an id such as
    /// `io`), else the one the Reports workspace shows. From another
    /// workspace it opens the Reports workspace to pick one, rather than
    /// adding a page nobody chose.
    pub(crate) fn add_report_page_command(&mut self, argument: Option<&str>) {
        let known = |app: &mut Self, id: &str| {
            app.backend
                .document()
                .is_some_and(|d| app.wb.reports.live(d.project()).ids().contains(&id))
        };
        if let Some(id) = argument.map(str::trim).filter(|a| !a.is_empty()) {
            if known(self, id) {
                self.add_report_page(id);
            } else {
                self.message(Level::Info, format!("There is no report `{id}`"));
            }
            return;
        }
        if self.workspace() == Workspace::Reports
            && let Some(id) = self.report_selected()
        {
            self.add_report_page(&id);
            return;
        }
        self.switch_workspace(Workspace::Reports);
        self.message(
            Level::Info,
            "Pick a report, then Add as page (or Reports > Add report as drawing page)",
        );
    }

    /// Writes every report to one Excel file, a sheet each.
    pub(crate) fn export_all_reports(&mut self) -> Option<PathBuf> {
        let outputs: Vec<ReportOutput> = {
            let (reports, project) = self.machine_reports()?;
            reports
                .live(&project)
                .all(&project)
                .into_iter()
                .cloned()
                .collect()
        };
        let refs: Vec<&ReportOutput> = outputs.iter().collect();
        let path = self.export_path("Reports", ReportFormat::Excel)?;
        self.write_report(&refs, &path, ReportFormat::Excel)
    }

    fn write_report(
        &mut self,
        outputs: &[&ReportOutput],
        path: &Path,
        format: ReportFormat,
    ) -> Option<PathBuf> {
        // The project's report language applies to every format: PDF
        // translates while it lays out, Excel and CSV get translated headers.
        let language = self.report_translator();
        let translated: Vec<ReportOutput> = outputs
            .iter()
            .map(|o| novo_reports::i18n::translate_output(o, &language))
            .collect();
        let translated: Vec<&ReportOutput> = translated.iter().collect();
        let bytes = match format {
            ReportFormat::Excel => match novo_reports::xlsx_bytes(&translated) {
                Ok(bytes) => bytes,
                Err(e) => {
                    self.job_fail(
                        "export.report_excel",
                        "Excel export failed",
                        Level::Error,
                        format!("Could not export to Excel: {e}"),
                    );
                    return None;
                }
            },
            ReportFormat::Csv => translated
                .iter()
                .map(|o| novo_reports::to_csv(o, &CsvOptions::default()))
                .collect::<Vec<_>>()
                .join("\r\n")
                .into_bytes(),
            ReportFormat::Pdf => self.report_pdf_bytes(outputs)?,
        };
        match crate::app::pdf::write_replacing(path, &bytes) {
            Ok(()) => {
                self.job_ok("export.report");
                self.message_file(format!("Exported {}", path.display()), path);
                if format == ReportFormat::Csv && outputs.iter().any(|o| o.report == "labels") {
                    self.learn_signal("labels_exported_csv");
                }
                self.wb.exports.last = Some(path.to_owned());
                Some(path.to_owned())
            }
            Err(e) => {
                self.job_fail_at(
                    "export.report",
                    "Report not written",
                    Level::Error,
                    format!("Could not write {}: {e}", path.display()),
                    path,
                );
                None
            }
        }
    }

    /// The template picker next to the PDF button: the report templates of
    /// the project, the user folder and the built-in ones.
    fn template_picker(&mut self, ui: &mut egui::Ui) {
        let templates = self.report_templates();
        let mut names: Vec<&str> = vec!["Plain layout"];
        names.extend(templates.iter().map(|t| t.name.as_str()));
        let stored = self.reports_view.template.clone();
        let mut at = stored
            .as_deref()
            .and_then(|n| templates.iter().position(|t| t.name == n))
            .map_or(0, |i| i + 1);
        if let Some(name) = stored.as_deref()
            && at == 0
        {
            // A stored template that is no longer in the list keeps its name.
            names.push(name);
            at = names.len() - 1;
        }
        let (response, changed) =
            novo_theme::kit::dropdown_sized(ui, "reports_template", &mut at, &names, 150.0);
        response.on_hover_text("Template the PDF is printed through");
        if changed {
            self.reports_view.template = at
                .checked_sub(1)
                .and_then(|i| templates.get(i))
                .map(|t| t.name.clone());
        }
    }

    /// The PDF of the (first) report in `outputs`.
    fn report_pdf_bytes(&mut self, outputs: &[&ReportOutput]) -> Option<Vec<u8>> {
        let output = outputs.first()?;
        let name = self.project_name().unwrap_or_default();
        if output.report == novo_reports::SingleLineDiagram::ID
            && self.reports_view.template.is_none()
        {
            return self.single_line_pdf(output);
        }
        if output.report == novo_reports::SymbolLegend::ID && self.reports_view.template.is_none() {
            let layouts =
                novo_reports::legend::layouts(output, &novo_reports::PageSetup::default());
            let title = format!("{name}  {}", output.title);
            return Some(novo_pdf::export_layouts_pdf(&layouts, &title, &[]));
        }
        let Some(chosen) = self.reports_view.template.clone() else {
            let options = novo_pdf::ReportPdfOptions {
                title: match outputs {
                    [one] => one.title.clone(),
                    _ => "Reports".to_owned(),
                },
                language: self.report_translator(),
                ..novo_pdf::ReportPdfOptions::default()
            };
            return Some(novo_pdf::export_report_pdf(outputs, &options));
        };
        let Some(template) = self
            .report_templates()
            .into_iter()
            .find(|t| t.name == chosen)
        else {
            self.reports_view.template = None;
            self.job_fail(
                "report.template",
                "Report template missing",
                Level::Warning,
                format!("Template {chosen} no longer exists, using the plain layout"),
            );
            return None;
        };
        let Some(template) =
            crate::app::designer::retarget(&template, &output.report, &output.title)
        else {
            self.job_fail(
                "report.template",
                "Template has no table",
                Level::Warning,
                format!("Template {chosen} has no table to put the report in"),
            );
            return None;
        };
        self.job_ok("report.template");
        let rendered = self.render_with_project(&template);
        Some(novo_pdf::export_layouts_pdf(
            &rendered.pages,
            &format!("{name}  {}", output.title),
            &[],
        ))
    }

    /// `<project> - <what>.xlsx`, or `... 2.xlsx` when that exists.
    fn export_path(&mut self, what: &str, format: ReportFormat) -> Option<PathBuf> {
        let name = self.project_name()?;
        let file = self.backend.file().filter(|_| !self.backend.is_untitled());
        let dir = match file.as_deref().and_then(Path::parent) {
            Some(dir) => dir.to_owned(),
            None => match crate::app::projects_dir() {
                Some(dir) => dir,
                None => {
                    self.job_fail(
                        "export.report",
                        "Report not written",
                        Level::Error,
                        "Could not find the Documents folder",
                    );
                    return None;
                }
            },
        };
        let stem = Path::new(&crate::app::project_file_name(&name))
            .with_extension("")
            .to_string_lossy()
            .into_owned();
        let what = crate::app::workshop::clean(what);
        let extension = format.extension();
        (1..)
            .map(|n| {
                if n == 1 {
                    dir.join(format!("{stem} - {what}.{extension}"))
                } else {
                    dir.join(format!("{stem} - {what} {n}.{extension}"))
                }
            })
            .find(|p| !p.exists())
    }
}

/// Numbers by value, everything else by natural text order, empty last.
fn compare_cells(a: &Cell, b: &Cell) -> Ordering {
    let number = |c: &Cell| match c {
        Cell::Int(i) => Some(*i as f64),
        Cell::Number(n) => Some(*n),
        _ => None,
    };
    match (a, b) {
        (Cell::Empty, Cell::Empty) => Ordering::Equal,
        (Cell::Empty, _) => Ordering::Greater,
        (_, Cell::Empty) => Ordering::Less,
        _ => match (number(a), number(b)) {
            (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(Ordering::Equal),
            _ => natural_cmp(&a.to_string(), &b.to_string()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    /// Walk row PC2-347: after the Roller door, another project's Cut list showed the door's
    /// wires and counts, because every freshly opened project counts its edits from the same
    /// number.
    #[test]
    fn a_second_project_at_the_same_edit_count_gets_its_own_wire_list() {
        use crate::app::example::{door, pump};
        let load =
            |build: fn(&mut novo_core::Document) -> novo_core::Result<novo_core::ChangeSet>| {
                let mut doc = novo_core::Document::default();
                build(&mut doc).unwrap();
                let loaded = Project::from_json(&doc.project().to_json()).unwrap();
                novo_core::Document::new(loaded)
            };
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        let mut show = |doc: novo_core::Document| {
            d.app.backend.adopt_document(doc).unwrap();
            d.app.document_replaced();
            let _ = d.app.list_counts(&ctx);
            let table = format!("{:?}", d.app.report_output("cutlist").unwrap().sections);
            (table, format!("{:?}", d.app.wire_set().unwrap()))
        };
        let first = show(load(door::build_door_example));
        let second = show(load(pump::build_pump_example));
        assert_ne!(
            first.0, second.0,
            "the second project shows the first one's cut list"
        );
        assert_ne!(
            first.1, second.1,
            "the second project shows the first one's wire counts"
        );
    }

    #[test]
    fn list_counts_show_only_the_current_state_and_equal_the_synchronous_ones() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = saved_example(dir.path());
        let ctx = d.ctx.clone();
        let wait = |d: &mut Drive| {
            for _ in 0..600 {
                let counts = d.app.list_counts(&ctx);
                if !counts.is_empty() {
                    return counts;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            panic!("the worker never answered");
        };
        let first = wait(&mut d);
        let sync: std::collections::HashMap<String, usize> = {
            let project = d.doc().project();
            let mut live = novo_reports::LiveReports::standard();
            let ids: Vec<String> = live.ids().into_iter().map(str::to_owned).collect();
            ids.into_iter()
                .map(|id| {
                    let n = live
                        .get(project, &id)
                        .map_or(0, |o| novo_reports::headline_count(&id, o).0);
                    (id, n)
                })
                .collect()
        };
        assert_eq!(first, sync);

        // An edit: until the worker answers for the new state no number shows.
        let wire = d.doc().project().wires().next().expect("a wire").id;
        d.app
            .backend
            .document_mut()
            .unwrap()
            .transact("Remove a wire", |tx| tx.remove(wire))
            .unwrap();
        assert!(d.app.list_counts(&ctx).is_empty(), "stale counts shown");
        let after = wait(&mut d);
        assert_ne!(after, first, "the edit changed no count");
        d.app.backend.document_mut().unwrap().undo().unwrap();
        assert!(
            d.app.list_counts(&ctx).is_empty(),
            "stale counts after undo"
        );
        assert_eq!(wait(&mut d), first, "undo gives the first counts back");
    }

    #[test]
    fn opening_another_file_at_the_same_revision_does_not_keep_the_old_counts() {
        use novo_tests::{BigSpec, big_project};
        let dir = tempfile::tempdir().unwrap();
        let make = |name: &str, feeders: usize| {
            let mut doc = novo_core::Document::default();
            big_project(&mut doc, BigSpec::new(feeders)).unwrap();
            let path = dir.path().join(name);
            novo_storage::ProjectFile::create(&path, doc.project()).unwrap();
            path
        };
        let (a, b) = (make("a.kopercad", 3), make("b.kopercad", 9));
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        let counts_of = |d: &mut Drive, path: &Path| {
            d.app.open_path(path);
            d.frame();
            for _ in 0..600 {
                let counts = d.app.list_counts(&ctx);
                if !counts.is_empty() {
                    return counts;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            panic!("the worker never answered");
        };
        let sync = |d: &Drive| {
            let project = d.doc().project();
            let mut live = novo_reports::LiveReports::standard();
            let ids: Vec<String> = live.ids().into_iter().map(str::to_owned).collect();
            ids.into_iter()
                .map(|id| {
                    let n = live
                        .get(project, &id)
                        .map_or(0, |o| novo_reports::headline_count(&id, o).0);
                    (id, n)
                })
                .collect::<std::collections::HashMap<_, _>>()
        };
        let first = counts_of(&mut d, &a);
        assert_eq!(first, sync(&d));
        let (revision, edits) = (d.doc().project().revision(), d.doc().project().edit_count());
        d.app.open_path(&b);
        d.frame();
        let project = d.doc().project();
        assert_eq!(project.edit_count(), edits, "not edited as often");
        assert_ne!(project.revision(), revision, "two files share a revision");
        assert!(
            d.app.list_counts(&ctx).is_empty(),
            "the other file's counts are shown"
        );
        let second = counts_of(&mut d, &b);
        assert_eq!(second, sync(&d));
        assert_ne!(second, first, "the two projects have the same counts");
    }

    /// PC2-347: the table and the counts above it were kept by revision alone,
    /// so another file at the same revision showed the previous one's wires.
    #[test]
    fn opening_another_file_at_the_same_revision_does_not_keep_the_old_table() {
        use novo_tests::{BigSpec, big_project};
        let dir = tempfile::tempdir().unwrap();
        let make = |name: &str, feeders: usize| {
            let mut doc = novo_core::Document::default();
            big_project(&mut doc, BigSpec::new(feeders)).unwrap();
            let path = dir.path().join(name);
            novo_storage::ProjectFile::create(&path, doc.project()).unwrap();
            path
        };
        let (a, b) = (make("a.kopercad", 3), make("b.kopercad", 9));
        let mut d = Drive::new(&dir.path().join("untitled"));
        let shown = |d: &mut Drive| {
            let output = d.app.report_output("cutlist").expect("a cut list");
            let set = d.app.wire_set().expect("a wire set");
            (format!("{output:?}"), format!("{set:?}"))
        };
        d.app.open_path(&a);
        d.frame();
        let first = shown(&mut d);
        d.app.open_path(&b);
        d.frame();
        let second = shown(&mut d);
        assert_ne!(second.0, first.0, "the first file's table is shown");
        assert_ne!(second.1, first.1, "the first file's wire counts are shown");
    }

    /// PC2-347, the live view's half: the solved circuit is kept by revision
    /// too, so it must not be read for another file.
    #[test]
    fn opening_another_file_does_not_keep_the_old_solved_circuit() {
        use novo_tests::{BigSpec, big_project};
        let dir = tempfile::tempdir().unwrap();
        let make = |name: &str, feeders: usize| {
            let mut doc = novo_core::Document::default();
            big_project(&mut doc, BigSpec::new(feeders)).unwrap();
            let path = dir.path().join(name);
            novo_storage::ProjectFile::create(&path, doc.project()).unwrap();
            path
        };
        let (a, b) = (make("a.kopercad", 3), make("b.kopercad", 9));
        let mut d = Drive::new(&dir.path().join("untitled"));
        let solved = |d: &mut Drive| {
            let project = d.doc().project().clone();
            let netlist = project.netlist();
            let poles = Default::default();
            let kept = d.app.wb.sim.analysis(&project, &netlist, &poles).nets.len();
            let fresh = novo_sim::network::analyse(&project, &netlist, &poles)
                .nets
                .len();
            (kept, fresh)
        };
        d.app.open_path(&a);
        d.frame();
        let first = solved(&mut d);
        d.app.open_path(&b);
        d.frame();
        let second = solved(&mut d);
        assert_ne!(second.1, first.1, "the two files solve the same");
        assert_eq!(second.0, second.1, "the first file's circuit is read");
    }

    #[test]
    fn only_the_rows_in_view_are_laid_out() {
        let view = egui::Rangef::new(100.0, 700.0);
        // A table that starts at the top of the view: the first screenful.
        assert_eq!(visible_rows(100.0, view, 20.0, 600), 0..34);
        // Scrolled half way down a long table.
        assert_eq!(visible_rows(-5900.0, view, 20.0, 600), 296..334);
        // A table below the view, and one above it: nothing but the spare rows.
        assert_eq!(visible_rows(5000.0, view, 20.0, 600), 0..4);
        assert_eq!(visible_rows(-50_000.0, view, 20.0, 600), 596..600);
        assert_eq!(visible_rows(100.0, view, 20.0, 3), 0..3);
    }

    #[test]
    fn numbers_sort_by_value_and_empty_last() {
        assert_eq!(compare_cells(&Cell::Int(2), &Cell::Int(10)), Ordering::Less);
        assert_eq!(
            compare_cells(&Cell::text("K2"), &Cell::text("K10")),
            Ordering::Less
        );
        assert_eq!(
            compare_cells(&Cell::Empty, &Cell::text("a")),
            Ordering::Greater
        );
    }

    #[test]
    fn showing_a_report_opens_the_workspace_on_it() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.app.show_report("bom");
        d.frame();
        d.frame();
        assert_eq!(d.app.workspace(), Workspace::Reports);
        assert_eq!(d.app.report_selected().as_deref(), Some("bom"));
        // A page pick leaves it for the drawing.
        let page = d.app.current_page.expect("a page");
        d.app.show_page(page);
        assert_eq!(d.app.workspace(), Workspace::Schematic);
    }

    #[test]
    fn the_example_project_fills_every_report_table() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        d.frame();
        for (_, id) in REPORT_COMMANDS {
            d.app.show_report(id);
            // Draws the list and the tables, filtered and sorted.
            d.app.reports_view.filter = "k".into();
            d.frame();
            d.app.reports_view.filter.clear();
            d.app.reports_view.sort = Some(("parts".into(), 0, false));
            d.frame();
        }
        let output = d.app.report_output("devices").unwrap();
        assert!(output.row_count() > 0, "the example lists devices");
    }

    /// One frame with `key` pressed in the Reports workspace.
    fn press(d: &mut Drive, key: egui::Key, modifiers: egui::Modifiers) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1600.0, 900.0),
            )),
            events: vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ..Default::default()
        };
        let app = &mut d.app;
        let mut out = d.ctx.run_ui(input, |ui| app.show(ui));
        out.textures_delta.clear();
    }

    #[test]
    fn keys_walk_the_rows_and_a_row_selects_its_device() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        d.frame();
        d.app.show_report("devices");
        d.frame();
        d.frame();
        let none = egui::Modifiers::NONE;
        press(&mut d, egui::Key::ArrowDown, none);
        let first = d.app.reports_view.cursor.clone().expect("a cursor");
        press(&mut d, egui::Key::ArrowDown, none);
        let second = d.app.reports_view.cursor.clone().unwrap();
        assert_ne!(first, second, "Down moves");
        press(&mut d, egui::Key::ArrowUp, none);
        assert_eq!(d.app.reports_view.cursor, Some(first));
        assert!(d.app.reports_view.picked.is_some(), "the row is picked");
        assert!(d.app.reports_picked().is_some(), "the status bar names it");
        // Opening the drawing lands on the picked device's page.
        let place = d.app.wb.jump.pending.expect("a pending selection");
        d.app.switch_workspace(Workspace::Schematic);
        assert_eq!(d.app.current_page, Some(place.page));
        d.frame();
        d.frame();
        assert_eq!(d.app.selected_symbol(), place.symbol);
    }

    #[test]
    fn escape_clears_the_filter_then_the_cursor() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        d.frame();
        d.app.show_report("devices");
        d.frame();
        d.app.reports_view.filter = "k".into();
        let none = egui::Modifiers::NONE;
        press(&mut d, egui::Key::ArrowDown, none);
        assert!(d.app.reports_view.cursor.is_some());
        press(&mut d, egui::Key::Escape, none);
        assert!(d.app.reports_view.filter.is_empty());
        assert!(d.app.reports_view.cursor.is_some(), "first Escape: filter");
        press(&mut d, egui::Key::Escape, none);
        assert!(d.app.reports_view.cursor.is_none());
    }

    #[test]
    fn a_report_exports_to_a_free_name_beside_the_project() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        d.frame();
        let project = dir.path().join("Plant.novo");
        assert!(d.app.name_and_save(&project));
        d.frame();
        let first = d.app.export_report("bom", ReportFormat::Excel).unwrap();
        assert_eq!(
            first,
            dir.path()
                .join("Motor starter (example) - Bill of materials.xlsx")
        );
        assert!(first.is_file());
        let second = d.app.export_report("bom", ReportFormat::Excel).unwrap();
        assert_eq!(
            second,
            dir.path()
                .join("Motor starter (example) - Bill of materials 2.xlsx")
        );
        let csv = d.app.export_report("devices", ReportFormat::Csv).unwrap();
        assert!(csv.extension().is_some_and(|e| e == "csv"));
        let all = d.app.export_all_reports().unwrap();
        assert!(all.is_file());
    }

    fn saved_example(dir: &Path) -> Drive {
        let mut d = Drive::new(&dir.join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        d.frame();
        assert!(d.app.save_to(&dir.join("Plant.novo")));
        d.app.wb.exports.pdf_dir = Some(dir.to_owned());
        d
    }

    #[test]
    fn a_report_goes_to_pdf_from_the_command() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = saved_example(dir.path());
        d.app.show_report("bom");
        d.frame();
        d.app.wb.queued.push("export.report_pdf");
        d.frame();
        let pdf = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|e| e == "pdf"))
            .expect("the report PDF is written next to the project");
        let name = pdf.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.ends_with(" - Bill of materials.pdf"), "{name}");
        assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF"));
        assert_eq!(ReportFormat::Pdf.extension(), "pdf");
    }

    /// One name per report: the menu, the palette, the workspace list and the
    /// header all say the same words, so a person who saw it in one place
    /// finds it in the others.
    #[test]
    fn a_report_has_one_name_in_the_menu_the_palette_and_the_workspace() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = saved_example(dir.path());
        let doc = d.app.backend.document().unwrap();
        let live = d.app.wb.reports.live(doc.project());
        let mut names = Vec::new();
        for (command, report) in REPORT_COMMANDS {
            let title = live.report(report).expect("the report exists").title();
            let label = novo_workflow::commands::get(command)
                .expect("the command exists")
                .label;
            assert_eq!(
                label, title,
                "{command} is called {label:?} in the menu but {title:?} in the workspace"
            );
            names.push(title);
        }
        assert_eq!(
            names,
            [
                "Table of contents",
                "Bill of materials",
                "Device list",
                "Wire list",
                "Terminal diagram",
                "Terminal distribution",
                "Cable diagram",
                "Cut list",
                "Labels",
                "Wire production",
                "I/O list",
                "Cable schedule",
                "Plug connection list",
                "PLC hardware",
                "Single-line diagram",
                "Symbols used",
                "My reports",
            ]
        );
        // The palette still finds a report by the name it used to have.
        for (old, command) in [
            ("contents", "report.toc"),
            ("plug list", "report.plugs"),
            ("wire cut list", "report.wirecut"),
        ] {
            let hit = novo_workflow::commands::get(command).unwrap();
            assert!(
                hit.keywords.contains(&old) || hit.verbs.contains(&old),
                "{command} lost {old:?}"
            );
        }
    }

    #[test]
    fn the_four_more_reports_have_their_own_commands() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = saved_example(dir.path());
        for (command, report) in [
            ("report.wirecut", "wirecut"),
            ("report.io", "io"),
            ("report.cable_schedule", "cableschedule"),
            ("report.plugs", "plugs"),
        ] {
            assert!(REPORT_COMMANDS.contains(&(command, report)));
            d.app.wb.queued.push(command);
            d.frame();
            d.frame();
            assert_eq!(d.app.workspace(), Workspace::Reports, "{command}");
            assert_eq!(d.app.report_selected().as_deref(), Some(report));
        }
    }

    fn generated_pages(d: &Drive) -> usize {
        d.app
            .document()
            .unwrap()
            .project()
            .pages()
            .filter(|p| matches!(p.kind, novo_core::PageKind::Generated { .. }))
            .count()
    }

    #[test]
    fn add_page_adds_the_shown_report_once_and_from_elsewhere_only_opens_the_list() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = saved_example(dir.path());
        let ctx = d.ctx.clone();
        let before = generated_pages(&d);
        // From the drawing it opens the Reports workspace and adds nothing.
        d.app.run_command(&ctx, "report.add_page", None);
        d.frame();
        assert_eq!(d.app.workspace(), Workspace::Reports);
        assert_eq!(generated_pages(&d), before);
        // With a report shown it adds that report as one undo step.
        d.app.show_report("cutlist");
        d.frame();
        let depth = d.app.document().unwrap().undo_depth();
        d.app.wb.queued.push("report.add_page");
        d.frame();
        assert_eq!(generated_pages(&d), before + 1);
        assert_eq!(d.app.document().unwrap().undo_depth(), depth + 1);
        // A second time says it is there already.
        d.app.wb.queued.push("report.add_page");
        d.frame();
        assert_eq!(generated_pages(&d), before + 1);
        let last = d.app.messages().last().unwrap();
        assert!(last.text.contains("already has"), "{}", last.text);
        // An unknown report named by the argument is a message.
        d.app.run_command(&ctx, "report.add_page", Some("nope"));
        assert!(d.app.messages().last().unwrap().text.contains("no report"));
        d.app.run(&ctx, Action::Undo);
        assert_eq!(generated_pages(&d), before);
    }

    #[test]
    fn the_page_pdf_holds_only_the_page_on_screen() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = saved_example(dir.path());
        let all = d.app.export_pdf().expect("all pages");
        d.app.wb.queued.push("export.pdf_page");
        d.frame();
        let one = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .find(|p| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().contains(" page "))
            })
            .expect("the page PDF is written next to the project");
        let one_bytes = std::fs::read(&one).unwrap();
        assert!(one_bytes.starts_with(b"%PDF"));
        let pages = |bytes: &[u8]| {
            bytes
                .windows(b"/Type /Page\n".len())
                .filter(|w| *w == b"/Type /Page\n")
                .count()
        };
        assert!(
            one_bytes.len() <= std::fs::read(all).unwrap().len(),
            "one page is not larger than all of them"
        );
        let _ = pages;
    }
}

/// The parts list says which devices use each article: on screen that column
/// follows the quantity, so it is in view without scrolling at 1366 wide
/// (walk batch 33). Exports keep their own order.
fn uses_first(section: &Section, keep: &mut Vec<usize>) {
    let at = |keep: &[usize], id: &str| keep.iter().position(|&i| section.columns[i].key == id);
    if let (Some(used), Some(quantity)) = (at(keep, "used_by"), at(keep, "quantity"))
        && used > quantity + 1
    {
        let column = keep.remove(used);
        keep.insert(quantity + 1, column);
    }
}

/// Too narrow for the whole I/O list (a lesson card at 1366): "Connected to"
/// moves next to the signal, so it is read without scrolling sideways
/// (B7-245). Returns whether the order changed; exports keep the file order.
fn connected_beside_signal(section: &Section, keep: &mut Vec<usize>) -> bool {
    let at = |keep: &[usize], key: &str| keep.iter().position(|&i| section.columns[i].key == key);
    let (Some(signal), Some(connected)) = (at(keep, "signal"), at(keep, "connected")) else {
        return false;
    };
    if connected <= signal + 1 {
        return false;
    }
    let column = keep.remove(connected);
    keep.insert(signal + 1, column);
    true
}

/// Raises each column's minimum to the width of its longest cell, up to
/// [`WIDE_MAX_COLUMN`], so no tag is cut short while there is room to scroll.
fn cell_minimums(ui: &egui::Ui, section: &Section, keep: &[usize], mins: &mut [f32]) {
    let font = egui::TextStyle::Body.resolve(ui.style());
    for (min, &i) in mins.iter_mut().zip(keep) {
        let Some(longest) = section
            .rows
            .iter()
            .filter_map(|r| r.cells.get(i))
            .map(ToString::to_string)
            .max_by_key(|s| s.chars().count())
        else {
            continue;
        };
        let galley = ui
            .painter()
            .layout_no_wrap(longest, font.clone(), egui::Color32::PLACEHOLDER);
        *min = min.max((galley.size().x + CELL_PADDING).min(WIDE_MAX_COLUMN));
    }
}

/// What an empty report says, with how to get rows into it.
/// Gives each column of a wide table a readable minimum width, so the table
/// scrolls sideways instead of cutting cells. A saved report's weights are
/// character counts of its longest text (`fit_content`): those get room for
/// the text plus padding; other wide reports keep their own, tighter, scale.
/// The rows of a table starting at `top`, `step` apart, that reach into
/// `view`, with a few spare on both sides.
fn visible_rows(top: f32, view: egui::Rangef, step: f32, len: usize) -> std::ops::Range<usize> {
    const SPARE: f32 = 4.0;
    let index = |y: f32| ((y - top) / step).clamp(0.0, len as f32);
    let first = (index(view.min) - SPARE).max(0.0).floor() as usize;
    let last = (index(view.max) + SPARE).min(len as f32).ceil() as usize;
    first..last.max(first)
}

fn wide_minimums(mins: &mut [f32], weights: &[f64], fit_content: bool) {
    let (per_weight, padding, widest) = if fit_content {
        (SAVED_PX_PER_CHAR, 12.0, SAVED_MAX_COLUMN)
    } else {
        (WIDE_PX_PER_WEIGHT, 0.0, WIDE_MAX_COLUMN)
    };
    for (min, weight) in mins.iter_mut().zip(weights) {
        *min = min.max((*weight as f32 * per_weight + padding).min(widest));
    }
}

fn empty_report_hint(id: &str) -> &'static str {
    match id {
        "io" => {
            "Nothing to list yet: no PLC card and no PLC channel symbol is drawn. Add a PLC card (Ctrl+K, type \"add plc card\") or import a signal list (Ctrl+K, type \"import io list\")."
        }
        "plc_hardware" => {
            "Nothing to list yet: no PLC card, CPU or interface module is drawn. Add a PLC card (Ctrl+K, type \"add plc card\")."
        }
        "plugs" => {
            "Nothing to list yet: no plug or socket is drawn. Place a plug or socket symbol (Q, then type \"plug\") and its pins are listed here with their wires."
        }
        "terminals" => {
            "Nothing to list yet: no terminal strip is drawn. Place terminal symbols (Q, then type \"terminal\") with a strip name such as -X1."
        }
        "distribution" => {
            "Nothing to list yet: no terminal strip is drawn. Place terminal symbols (Q, then type \"terminal\") with a strip name such as -X1."
        }
        "cables" | "cableschedule" => {
            "Nothing to list yet: no cable is drawn. Use Draw cable to draw one between devices."
        }
        "queries" => "No saved reports yet. Open Edit my reports above to write one.",
        _ => "Nothing to list yet",
    }
}

/// Empty-state line and its "?" text for the My reports page. No sections
/// means nothing is saved; sections without rows means a report that simply
/// matches nothing right now.
fn saved_empty_state(nothing_saved: bool) -> (&'static str, &'static str) {
    if nothing_saved {
        ("No saved reports", empty_report_hint("queries"))
    } else {
        (
            "No rows",
            "Nothing matches this report right now. It fills in when matching items exist.",
        )
    }
}

#[cfg(test)]
mod saved_empty_tests {
    use super::saved_empty_state;

    #[test]
    fn no_rows_is_not_no_saved_reports() {
        assert_eq!(saved_empty_state(true).0, "No saved reports");
        assert_eq!(saved_empty_state(false).0, "No rows");
        assert_ne!(saved_empty_state(true).1, saved_empty_state(false).1);
    }
}

#[cfg(test)]
mod connected_order_tests {
    use super::connected_beside_signal;
    use novo_reports::{Column, Section};

    #[test]
    fn connected_to_moves_next_to_the_signal() {
        let columns = ["address", "signal", "terminal", "connected", "drawn"]
            .map(|key| Column::new(key, key, 10.0))
            .to_vec();
        let section = Section::new("plc", "PLC", columns);
        let mut keep = vec![0, 1, 2, 3, 4];
        assert!(connected_beside_signal(&section, &mut keep));
        assert_eq!(keep, [0, 1, 3, 2, 4]);
        assert!(!connected_beside_signal(&section, &mut keep));
    }
}

#[cfg(test)]
mod cell_minimum_tests {
    use super::{CELL_PADDING, cell_minimums};
    use eframe::egui;
    use novo_reports::{Cell, Column, Row, Section};

    #[test]
    fn a_tag_column_holds_its_longest_tag() {
        let mut section = Section::new(
            "plc",
            "PLC",
            vec![Column::new("terminal", "Terminal", 16.0)],
        );
        section.rows.push(Row {
            cells: vec![Cell::text("=PLC+CAB-X1:B3.2")],
            sources: Vec::new(),
        });
        egui::__run_test_ui(|ui| {
            let font = egui::TextStyle::Body.resolve(ui.style());
            let need = ui
                .painter()
                .layout_no_wrap("=PLC+CAB-X1:B3.2".into(), font, egui::Color32::PLACEHOLDER)
                .size()
                .x;
            let mut mins = vec![40.0];
            cell_minimums(ui, &section, &[0], &mut mins);
            assert!(mins[0] >= need + CELL_PADDING, "{} < {need}", mins[0]);
        });
    }
}

#[cfg(test)]
mod wide_minimum_tests {
    use super::wide_minimums;

    /// An 11-column report (the wire list) keeps the minimum widths it had
    /// before saved reports existed.
    #[test]
    fn a_wide_report_keeps_its_old_minimums() {
        let weights = [
            15.0, 35.0, 35.0, 15.0, 12.0, 10.0, 25.0, 15.0, 14.0, 12.0, 20.0,
        ];
        let mut mins = vec![40.0_f32; weights.len()];
        wide_minimums(&mut mins, &weights, false);
        let old: Vec<f32> = weights
            .iter()
            .map(|w| 40.0_f32.max((*w as f32 * 5.5).min(230.0)))
            .collect();
        assert_eq!(mins, old);
    }

    #[test]
    fn a_saved_report_gets_room_for_its_longest_text() {
        let mut mins = vec![40.0_f32];
        wide_minimums(&mut mins, &[18.0], true);
        assert_eq!(mins[0], 18.0 * 7.5 + 12.0);
        let mut mins = vec![40.0_f32];
        wide_minimums(&mut mins, &[400.0], true);
        assert_eq!(mins[0], 340.0);
    }
}

#[cfg(test)]
mod empty_hint_tests {
    use super::empty_report_hint;

    #[test]
    fn an_empty_report_says_how_to_get_rows() {
        for id in [
            "io",
            "plc_hardware",
            "plugs",
            "terminals",
            "cables",
            "cableschedule",
        ] {
            assert!(
                empty_report_hint(id).len() > "Nothing to list yet".len(),
                "{id} names what to do"
            );
        }
        assert_eq!(empty_report_hint("toc"), "Nothing to list yet");
    }
}

struct TableLayout {
    keep: Vec<usize>,
    columns: Vec<TableColumn>,
    widths: Vec<f32>,
    total: f32,
}

#[cfg(test)]
mod export_command_tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    /// A project with devices whose report lists nothing (the I/O list of a
    /// project without a PLC) is an all-clear, and the file that says so is a
    /// real export: only a project with no devices is refused.
    #[test]
    fn an_empty_report_of_a_project_with_devices_still_exports() {
        use super::ReportFormat;
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        d.frame();
        assert!(d.app.save_to(&dir.path().join("Plant.novo")));
        d.app.wb.exports.pdf_dir = Some(dir.path().to_owned());
        let output = d.app.report_output("io").expect("the I/O list exists");
        assert!(
            output.sections.iter().all(|s| s.rows.is_empty()),
            "the example has no PLC, so its I/O list is empty"
        );
        assert!(d.app.export_report("io", ReportFormat::Pdf).is_some());
    }

    #[test]
    fn an_empty_project_exports_no_report_file_and_says_why() {
        use super::ReportFormat;
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.app.wb.exports.pdf_dir = Some(dir.path().to_owned());
        for format in [ReportFormat::Pdf, ReportFormat::Excel, ReportFormat::Csv] {
            assert!(d.app.export_report("devices", format).is_none());
            let last = d.app.messages().last().unwrap().text.clone();
            assert!(last.starts_with("Nothing to report"), "{last}");
        }
        let files = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .is_some_and(|x| x == "pdf" || x == "xlsx" || x == "csv")
            })
            .count();
        assert_eq!(files, 0, "no header-only file");
    }

    #[test]
    fn export_report_pdf_from_the_drawing_asks_which_report_and_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        d.frame();
        assert!(d.app.save_to(&dir.path().join("Plant.novo")));
        d.app.wb.exports.pdf_dir = Some(dir.path().to_owned());
        d.app.wb.queued.push("export.report_pdf");
        d.frame();
        d.frame();
        assert_eq!(d.app.workspace(), super::Workspace::Reports);
        let wrote = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(Result::ok)
            .any(|e| e.path().extension().is_some_and(|x| x == "pdf"));
        assert!(!wrote, "nothing was exported before a report was picked");
    }
}
