//! Bench output: what a workshop that cuts, strips and crimps by hand takes
//! to the bench. Reports > Bench output (Ctrl+K "bench output") opens the
//! window; the three PDFs also have commands of their own:
//!
//! - bench cut list: wires grouped by cross-section and colour, tick boxes,
//!   strip lengths, ferrules and the cut length with the end allowance
//!   (lengths that are estimates carry a `~`);
//! - ferrule table: how many of which size and colour to crimp, twin
//!   ferrules where two wires share a clamp, spares, and the ferrule
//!   standard (colour, contact and overall length, crimp profile and tool die
//!   per cross-section) it was worked
//!   out with, editable here and saved in the project;
//! - label sheets: wire flags, cut piece labels (one per wire to cut, with
//!   length, size and both sleeves), terminal, device and cable labels on A4
//!   sticker sheets or on tape, at 1:1.
//!
//! Files are written next to the project, like the other exports. The
//! window works on a draft of the standard and the label settings; "Save to
//! project" stores them (one undo step) and the exports always use what the
//! window shows.

use novo_theme::kit::DragUi as _;
use std::path::{Path, PathBuf};

use eframe::egui;
use novo_reports::{
    BenchCut, FerruleSize, FerruleStandard, FerruleTable, LabelRun, LabelSettings, LabelStock,
    Labels, Report, ReportOutput, SIZES_MM2, SheetGrid, TapeStock, UnsetWires, WireCutJob,
    WireDefaults, apply_wire_defaults, ferrule_counts, is_estimate, label_items, layout_labels,
    stock_presets, unset_wires, wire_cut_jobs_with, with_spares,
};
use novo_theme::table::{
    ROW_HEIGHT, RowState, TableAlign, TableCell, TableColumn, column_widths_min, header_min_widths,
    table_header, table_row,
};

use super::pdf::write_replacing;
use super::sheets::{hash, ours_or_free};
use super::{Level, NovoApp};

pub(in crate::app) mod packet;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Tab {
    #[default]
    CutList,
    Ferrules,
    Labels,
    Kitting,
}

/// What was computed for one project revision and ferrule standard.
struct Cache {
    revision: u64,
    standard: FerruleStandard,
    jobs: Vec<WireCutJob>,
    /// The cables the jobs are cores of, each once.
    cables: Vec<novo_reports::CableRun>,
    labels: ReportOutput,
    /// Wires of the cut list that still have no size or colour.
    unset: UnsetWires,
}

/// The size and colour typed into the "fill in" row of the cut list tab.
#[derive(Clone, Default)]
struct DefaultsDraft {
    size_mm2: Option<f64>,
    fill_colours: bool,
    /// Colour code for wires that are not earth or neutral.
    colour: String,
}

/// The window's state: the drafts being edited and the last computation.
pub(super) struct BenchState {
    pub(super) tab: Tab,
    pub(super) standard: FerruleStandard,
    pub(super) labels: LabelSettings,
    cache: Option<Cache>,
    defaults: DefaultsDraft,
    /// The sides of the printed check square as typed, mm.
    check: [String; 3],
    /// The Kitting tab's draft settings and plan.
    pub(super) kit: super::kitting::KitDraft,
}

impl BenchState {
    fn open(standard: FerruleStandard, labels: LabelSettings) -> BenchState {
        BenchState {
            tab: Tab::default(),
            standard,
            labels,
            cache: None,
            defaults: DefaultsDraft {
                colour: "BK".into(),
                ..DefaultsDraft::default()
            },
            check: [String::new(), String::new(), "100".into()],
            kit: super::kitting::KitDraft::default(),
        }
    }
}

/// What the bench PDFs are made from: the project's wire jobs under a
/// ferrule standard, and the label settings.
pub(super) struct Inputs {
    pub(super) standard: FerruleStandard,
    pub(super) labels: LabelSettings,
}

pub(super) fn pdf_options(
    title: String,
    keys: impl Iterator<Item = String>,
    language: novo_reports::i18n::Translator,
) -> novo_pdf::ReportPdfOptions {
    novo_pdf::ReportPdfOptions {
        title,
        language,
        // Rows tall enough to tick and to pencil a note on.
        row_mm: keys.map(|k| (k, 8.0)).collect(),
        ..novo_pdf::ReportPdfOptions::default()
    }
}

impl NovoApp {
    /// Opens the Bench output window on the project's saved settings.
    pub(super) fn open_bench(&mut self) {
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        self.wb.modes.bench = Some(BenchState::open(
            FerruleStandard::of(project),
            LabelSettings::of(project),
        ));
    }

    /// The window's drafts when it is open, else the project's settings.
    pub(super) fn bench_inputs(&self) -> Option<Inputs> {
        if let Some(state) = &self.wb.modes.bench {
            return Some(Inputs {
                standard: state.standard.clone(),
                labels: state.labels.clone(),
            });
        }
        let project = self.backend.document()?.project();
        Some(Inputs {
            standard: FerruleStandard::of(project),
            labels: LabelSettings::of(project),
        })
    }

    pub(super) fn bench_path(&mut self, what: &str, ext: &str) -> Option<PathBuf> {
        let (dir, stem) = self.export_base()?;
        Some(ours_or_free(
            &dir,
            &format!("{stem} {what}"),
            ext,
            &self.wb.exports.sheets,
        ))
    }

    pub(super) fn bench_write(
        &mut self,
        job: &'static str,
        path: &Path,
        bytes: &[u8],
        what: &str,
    ) -> Option<PathBuf> {
        let replaced = path.exists();
        match write_replacing(path, bytes) {
            Ok(()) => {
                self.wb.exports.sheets.insert(path.to_owned(), hash(bytes));
                let verb = if replaced { "Replaced" } else { "Exported" };
                self.job_ok(job);
                self.message_file(format!("{verb} {what}: {}", path.display()), path);
                self.wb.exports.last = Some(path.to_owned());
                Some(path.to_owned())
            }
            Err(e) => {
                self.job_fail_at(
                    job,
                    "Bench file not written",
                    Level::Error,
                    format!("Could not write {}: {e}", path.display()),
                    path,
                );
                None
            }
        }
    }

    /// Puts the window's default size and colours on the wires that have
    /// none, as one undo step, and says how many it changed.
    pub(super) fn fill_wire_defaults(&mut self, defaults: &WireDefaults) {
        // The count is in wires of the cut list (one per connection), the same
        // unit as the "Size N wires" button; a connection can hold several
        // wire records.
        let before = self
            .backend
            .document()
            .map(|d| unset_wires(d.project()))
            .unwrap_or_default();
        if !self.edit_project("Fill in wire sizes and colours", |tx| {
            apply_wire_defaults(tx, defaults)?;
            Ok(())
        }) {
            return;
        }
        let after = self
            .backend
            .document()
            .map(|d| unset_wires(d.project()))
            .unwrap_or_default();
        let sized = before
            .connections_no_size
            .saturating_sub(after.connections_no_size);
        let coloured = before
            .connections_no_colour
            .saturating_sub(after.connections_no_colour);
        let text = match (sized, coloured) {
            (0, 0) => "No wire needed a size or a colour".to_owned(),
            (s, 0) => format!("Set the size of {}", super::count_words::wires(s)),
            (0, c) => format!("Set the colour of {}", super::count_words::wires(c)),
            (s, c) => format!("Set the size of {s} wires and the colour of {c}"),
        };
        self.message(Level::Info, text);
    }

    pub(super) fn export_bench_cut(&mut self) -> Option<PathBuf> {
        let path = self.bench_path("bench cut list", "pdf")?;
        self.export_bench_cut_to(&path)
    }

    /// Writes the bench cut list PDF to `path`.
    pub fn export_bench_cut_to(&mut self, path: &Path) -> Option<PathBuf> {
        let inputs = self.bench_inputs()?;
        if !inputs.standard.is_valid() {
            self.job_fail(
                "export.bench_cut",
                "Cut list not written",
                Level::Warning,
                "The ferrule standard has a size twice or a value that is not a number above zero",
            );
            return None;
        }
        let name = self.machine_title().unwrap_or_default();
        let project = self.machine()?;
        let jobs = wire_cut_jobs_with(&project, &inputs.standard);
        if jobs.is_empty() {
            self.message(Level::Info, "No wires to cut yet: connect two device pins");
            return None;
        }
        let report = BenchCut::build(&project, &jobs);
        let options = pdf_options(
            format!("{name}  Bench cut list"),
            report.sections.iter().map(|s| s.key.clone()),
            self.report_translator(),
        );
        let bytes = novo_pdf::export_report_pdf(&[&report], &options);
        let estimates = jobs.iter().filter(|j| is_estimate(&j.basis)).count();
        let what = if estimates == 0 {
            format!("bench cut list ({} wires)", jobs.len())
        } else {
            format!(
                "bench cut list ({} wires, {estimates} lengths are estimates)",
                jobs.len()
            )
        };
        self.bench_write("export.bench_cut", path, &bytes, &what)
    }

    /// The machine job file (CSV) under the window's draft standard, so it
    /// agrees with the bench PDFs.
    pub(super) fn export_machine_csv(&mut self) -> Option<PathBuf> {
        let path = self.bench_path("wire cut", "csv")?;
        self.export_machine_csv_to(&path)
    }

    /// Writes the machine job file to `path`.
    pub fn export_machine_csv_to(&mut self, path: &Path) -> Option<PathBuf> {
        let inputs = self.bench_inputs()?;
        if !inputs.standard.is_valid() {
            self.job_fail(
                "export.machine_csv",
                "Machine file not written",
                Level::Warning,
                "The ferrule standard has a size twice or a value that is not a number above zero",
            );
            return None;
        }
        let project = self.machine()?;
        let jobs = wire_cut_jobs_with(&project, &inputs.standard);
        if jobs.is_empty() {
            self.message(Level::Info, "No wires to cut yet: connect two device pins");
            return None;
        }
        let options = novo_reports::CsvOptions {
            delimiter: ';',
            ..novo_reports::CsvOptions::default()
        };
        let text = novo_reports::wire_cut_csv(&jobs, &options);
        self.bench_write(
            "export.machine_csv",
            path,
            text.as_bytes(),
            &format!("{} wires", jobs.len()),
        )
    }

    pub(super) fn export_ferrules(&mut self) -> Option<PathBuf> {
        let path = self.bench_path("ferrules", "pdf")?;
        self.export_ferrules_to(&path)
    }

    /// Writes the ferrule table PDF to `path`.
    pub fn export_ferrules_to(&mut self, path: &Path) -> Option<PathBuf> {
        let inputs = self.bench_inputs()?;
        if !inputs.standard.is_valid() {
            self.job_fail(
                "export.ferrules",
                "Ferrule list not written",
                Level::Warning,
                "The ferrule standard has a size twice or a value that is not a number above zero",
            );
            return None;
        }
        let name = self.machine_title().unwrap_or_default();
        let project = self.machine()?;
        let jobs = wire_cut_jobs_with(&project, &inputs.standard);
        let report = FerruleTable::build(&project, &jobs, &inputs.standard);
        if report.section("ferrules").is_none() && report.section("lugs").is_none() {
            let (unknown, off) = novo_reports::ends_without_ferrule(&jobs);
            let why = if jobs.is_empty() {
                "No ferrules to crimp yet: connect two device pins".to_owned()
            } else if unknown > 0 {
                format!(
                    "No ferrules to crimp: {unknown} wire ends have no wire size. Set the size on the wires (select them, Inspector), or fill it in for all of them under Reports > Bench output > Cut list"
                )
            } else if off > 0 {
                "No ferrules to crimp: ferrules are switched off on every wire".to_owned()
            } else {
                "No ferrules to crimp yet".to_owned()
            };
            self.job_fail(
                "export.ferrules",
                "Ferrule list not written",
                Level::Warning,
                why,
            );
            return None;
        }
        let options = pdf_options(
            format!("{name}  Ferrules"),
            std::iter::once("ferrules".to_owned()),
            self.report_translator(),
        );
        let bytes = novo_pdf::export_report_pdf(&[&report], &options);
        self.bench_write("export.ferrules", path, &bytes, "ferrule table")
    }

    /// The label run for the current settings.
    fn label_run(&self, inputs: &Inputs) -> Option<(LabelRun, usize)> {
        let project = self.machine()?;
        let report = Labels.generate(&project);
        let items = label_items(&report, &inputs.labels.kinds);
        let count = items.len();
        Some((layout_labels(&items, &inputs.labels), count))
    }

    pub(super) fn export_labels(&mut self) -> Option<PathBuf> {
        let (dir, stem) = self.export_base()?;
        let path = Self::pick_pdf("Save the label sheets", &dir, &format!("{stem} labels.pdf"))?;
        self.export_labels_to(&path)
    }

    /// Writes the label sheets PDF to `path`.
    pub fn export_labels_to(&mut self, path: &Path) -> Option<PathBuf> {
        let inputs = self.bench_inputs()?;
        if !inputs.labels.is_valid() {
            self.job_fail(
                "export.labels",
                "Labels not written",
                Level::Warning,
                "The label stock does not fit its sheet: check the sizes",
            );
            return None;
        }
        let (run, items) = self.label_run(&inputs)?;
        if run.pages.is_empty() {
            self.message(Level::Info, "No labels to print for the chosen kinds yet");
            return None;
        }
        let name = self.machine_title().unwrap_or_default();
        let bytes = novo_pdf::export_layouts_pdf(&run.pages, &format!("{name}  Labels"), &[]);
        let mut what = format!(
            "{} on {}",
            super::count_words::count(run.labels, "label", "labels"),
            if run.per_page > 1 {
                super::count_words::count(run.pages.len(), "sheet", "sheets")
            } else {
                super::count_words::count(run.pages.len(), "piece of tape", "pieces of tape")
            }
        );
        if items != run.labels {
            what.push_str(&format!(
                " ({items} labels x {} copies)",
                inputs.labels.copies
            ));
        }
        if run.too_small > 0 {
            what.push_str(&format!(
                "; {} have text under 2 mm, use bigger labels",
                run.too_small
            ));
        }
        self.bench_write("export.labels", path, &bytes, &what)
    }

    /// The chosen label kinds as Brother P-touch Editor database files, one
    /// per kind.
    pub(super) fn export_labels_csv(&mut self) -> Vec<PathBuf> {
        let Some((dir, stem)) = self.export_base() else {
            return Vec::new();
        };
        let kinds = self.label_csv_kinds();
        let name = if kinds.len() == 1 {
            format!("{stem} labels {} brother.csv", kinds[0])
        } else {
            format!("{stem} labels brother.csv")
        };
        let Some(path) = crate::dialogs::FileDialog::new()
            .set_title("Save the label files")
            .set_directory(&dir)
            .set_file_name(name)
            .add_filter("CSV", &["csv"])
            .save_file()
        else {
            return Vec::new();
        };
        let path = if path.extension().is_some() {
            path
        } else {
            path.with_extension("csv")
        };
        if kinds.len() == 1 {
            return self.export_labels_csv_to(&path);
        }
        // One file per kind, named after the chosen name, beside it.
        let chosen_dir = path.parent().map(Path::to_owned).unwrap_or(dir);
        let chosen = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or(stem);
        self.export_labels_csv_in(&chosen_dir, &chosen)
    }

    /// The label kinds a CSV export writes: the ones with rows.
    fn label_csv_kinds(&mut self) -> Vec<String> {
        let Some(inputs) = self.bench_inputs() else {
            return Vec::new();
        };
        let Some(project) = self.machine() else {
            return Vec::new();
        };
        let report = Labels.generate(&project);
        let kinds: Vec<String> = if inputs.labels.kinds.is_empty() {
            Labels::KINDS.iter().map(|k| (*k).to_owned()).collect()
        } else {
            inputs.labels.kinds.clone()
        };
        kinds
            .into_iter()
            .filter(|k| report.section(k).is_some())
            .collect()
    }

    /// The one label kind with rows, as a Brother file at exactly `path`.
    pub fn export_labels_csv_to(&mut self, path: &Path) -> Vec<PathBuf> {
        let kinds = self.label_csv_kinds();
        let Some(project) = self.machine() else {
            return Vec::new();
        };
        let Some(kind) = kinds.first() else {
            self.message(Level::Info, "No labels to export for the chosen kinds yet");
            return Vec::new();
        };
        let report = Labels.generate(&project);
        let text = novo_reports::labels_csv(
            &report,
            &[kind.as_str()],
            novo_reports::LabelLayout::Brother,
        );
        self.bench_write(
            "export.labels",
            path,
            text.as_bytes(),
            &format!("{kind} labels"),
        )
        .into_iter()
        .collect()
    }

    /// [`Self::export_labels_csv`] into `dir`, files named after `stem`.
    pub fn export_labels_csv_in(&mut self, dir: &Path, stem: &str) -> Vec<PathBuf> {
        let kinds = self.label_csv_kinds();
        let Some(project) = self.machine() else {
            return Vec::new();
        };
        let report = Labels.generate(&project);
        let mut out = Vec::new();
        for kind in kinds {
            let text = novo_reports::labels_csv(
                &report,
                &[kind.as_str()],
                novo_reports::LabelLayout::Brother,
            );
            let path = ours_or_free(
                dir,
                &format!("{stem} labels {kind} brother"),
                "csv",
                &self.wb.exports.sheets,
            );
            if let Some(p) = self.bench_write(
                "export.labels",
                &path,
                text.as_bytes(),
                &format!("{kind} labels"),
            ) {
                out.push(p);
            }
        }
        if out.is_empty() {
            self.message(Level::Info, "No labels to export for the chosen kinds yet");
        }
        out
    }

    // ---------------------------------------------------------------- window

    pub(super) fn bench_window(&mut self, ctx: &egui::Context) {
        let Some(mut state) = self.wb.modes.bench.take() else {
            return;
        };
        // The bench pack describes the machine of the current choice.
        let generation = self.machine_generation();
        let Some(machine) = self.machine() else {
            return;
        };
        let project: &novo_core::Project = &machine;
        let revision = project.revision() ^ (generation << 40);
        let stale = state
            .cache
            .as_ref()
            .is_none_or(|c| c.revision != revision || c.standard != state.standard);
        if stale && state.standard.is_valid() {
            let jobs = wire_cut_jobs_with(project, &state.standard);
            state.cache = Some(Cache {
                revision,
                standard: state.standard.clone(),
                cables: novo_reports::cable_runs(project, &jobs),
                jobs,
                labels: Labels.generate(project),
                unset: unset_wires(project),
            });
        }
        let stored_standard = FerruleStandard::of(project);
        let stored_labels = LabelSettings::of(project);
        let stored_kitting = novo_reports::KitSettings::of(project);
        let picked = novo_reports::kitting::picked(project);
        if matches!(state.tab, Tab::Kitting) {
            state.kit.refresh(project, &stored_kitting);
        }
        let rules = novo_routing::WireRules::of(project);
        let ready = state
            .cache
            .as_ref()
            .map(|c| readiness(&c.jobs, self.view3d_has_cabinet()))
            .unwrap_or_default();

        let meter = state
            .cache
            .as_ref()
            .map(|c| novo_reports::autopilot::ready(&c.jobs, self.view3d_has_cabinet()));
        let mut open = true;
        let mut action: Option<Act> = None;
        let mut paper = self.wb.exports.paper;
        let stale = self.workpack_stale_note();
        let tab_before = state.tab;
        let mut tab_rects: Vec<egui::Rect> = Vec::new();
        // The window holds wide tables (wire, ends, length basis). Docked beside a Learn card it
        // cut the columns off and squeezed the card (R2B36-1/2, R2B37-7), so during a lesson it
        // opens floating and wide; otherwise it docks as before. The title bar still moves it.
        let in_lesson = self.learn_active();
        let size = if in_lesson {
            [760.0, 600.0]
        } else {
            [560.0, 640.0]
        };
        let mut dialog = super::panel::dialog(ctx, "Bench output", size);
        if in_lesson {
            dialog = dialog.floating();
        }
        let shown = dialog
            .tall()
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                // A docked pane scrolls both ways, which gives the content an
                // endless width: wrap the button rows at the visible width so
                // every control stays reachable.
                // The vertical scroll bar takes its room out of that width: without
                // this the "63 %" at the right lost its sign (B7-513).
                let bar = ui.spacing().scroll.allocated_width() + 4.0;
                let visible = ui.clip_rect().right() - ui.cursor().left() - bar;
                ui.set_max_width(visible.max(200.0));
                if let Some(ready) = meter {
                    super::autopilot::meter(ui, ready);
                    ui.add_space(6.0);
                }
                workshop_strip(
                    ui,
                    &mut paper,
                    &mut state.check,
                    &mut action,
                    stale.as_deref(),
                );
                ui.add_space(6.0);
                readiness_strip(ui, &ready, &mut action);
                let mut tab = match state.tab {
                    Tab::CutList => 0,
                    Tab::Ferrules => 1,
                    Tab::Labels => 2,
                    Tab::Kitting => 3,
                };
                let (changed, rects) = novo_theme::widgets::tabs_with_rects(
                    ui,
                    &mut tab,
                    &["Cut list", "Ferrules", "Labels", "Kitting"],
                );
                tab_rects = rects;
                if changed {
                    state.tab = [Tab::CutList, Tab::Ferrules, Tab::Labels, Tab::Kitting][tab];
                }
                ui.add_space(8.0);
                match state.tab {
                    Tab::CutList => cut_tab(ui, &mut state, &rules, &mut action),
                    Tab::Ferrules => ferrule_tab(ui, &mut state, &stored_standard, &mut action),
                    Tab::Labels => label_tab(ui, &mut state, &stored_labels, &mut action),
                    Tab::Kitting => {
                        let mut kit_act = None;
                        super::kitting::kit_tab(
                            ui,
                            &mut state.kit,
                            &stored_kitting,
                            &picked,
                            &mut kit_act,
                        );
                        match kit_act {
                            Some(super::kitting::KitAct::Export) => {
                                action = Some(Act::ExportKitting)
                            }
                            Some(super::kitting::KitAct::Save(s)) => {
                                action = Some(Act::SaveKitting(s));
                            }
                            Some(super::kitting::KitAct::Pick(line, on)) => {
                                action = Some(Act::PickKit(line, on));
                            }
                            None => {}
                        }
                    }
                }
            });
        if let Some(shown) = shown {
            self.anchor("bench.window", shown.response.rect, "Bench output");
        }
        for (rect, (id, label)) in tab_rects.iter().zip([
            ("bench.tab.cut", "Cut list tab"),
            ("bench.tab.ferrules", "Ferrules tab"),
            ("bench.tab.labels", "Labels tab"),
            ("bench.tab.kitting", "Kitting tab"),
        ]) {
            self.anchor(id, *rect, label);
        }
        // Controls inside the window that were noted as they were drawn.
        for noted in super::cabinet::bar::take_noted(ctx) {
            self.anchor_clicked(noted.id, noted.rect, noted.label, noted.clicked);
        }
        if state.tab != tab_before {
            match state.tab {
                Tab::Ferrules => self.learn_signal("bench_ferrules"),
                Tab::Labels => self.learn_signal("bench_labels"),
                Tab::Kitting => self.learn_signal("bench_kitting"),
                Tab::CutList => {}
            }
        }
        self.wb.exports.paper = paper;
        if open {
            self.wb.modes.bench = Some(state);
        }
        match action {
            Some(Act::Run(command)) => self.run_command(ctx, command, None),
            Some(Act::ExportWorkshop) => {
                self.learn_command("export.workshop");
                self.export_workshop();
            }
            Some(Act::PreviewWorkshop) => self.open_print_preview_workshop(),
            Some(Act::ExportScaleCheck) => {
                self.learn_command("export.scale_check");
                self.export_scale_check();
            }
            Some(Act::ExportPacket) => {
                self.learn_command("export.bench_packet");
                self.export_bench_packet();
            }
            Some(Act::ExportCut) => {
                self.export_bench_cut();
            }
            Some(Act::ExportMachineCsv) => {
                self.export_machine_csv();
            }
            Some(Act::ExportFerrules) => {
                self.export_ferrules();
            }
            Some(Act::ExportLabels) => {
                self.export_labels();
            }
            Some(Act::ExportLabelsCsv) => {
                self.export_labels_csv();
            }
            Some(Act::ExportKitting) => {
                self.export_kitting();
            }
            Some(Act::PickKit(line, on)) => {
                let mut lines = picked.clone();
                if on {
                    lines.insert(line);
                } else {
                    lines.remove(&line);
                }
                let label = if on {
                    "Pick kit line"
                } else {
                    "Unpick kit line"
                };
                self.cabinet_edit(label, move |tx| {
                    novo_reports::kitting::set_picked(tx, &lines)
                });
            }
            Some(Act::SaveKitting(settings)) => {
                self.cabinet_edit("Kitting settings", move |tx| {
                    novo_reports::KitSettings::store(tx, &settings)
                });
            }
            Some(Act::FillDefaults(defaults)) => self.fill_wire_defaults(&defaults),
            Some(Act::SaveStandard(standard)) => {
                self.cabinet_edit("Ferrule standard", move |tx| {
                    FerruleStandard::store(tx, &standard)
                });
            }
            Some(Act::SaveLabels(labels)) => {
                self.cabinet_edit("Label settings", move |tx| {
                    LabelSettings::store(tx, &labels)
                });
            }
            None => {}
        }
    }
}

enum Act {
    /// A fix button of the readiness strip: runs this command.
    Run(&'static str),
    ExportWorkshop,
    ExportScaleCheck,
    ExportPacket,
    PreviewWorkshop,
    ExportCut,
    ExportMachineCsv,
    ExportFerrules,
    ExportLabels,
    ExportLabelsCsv,
    ExportKitting,
    SaveKitting(novo_reports::KitSettings),
    PickKit(String, bool),
    FillDefaults(WireDefaults),
    SaveStandard(FerruleStandard),
    SaveLabels(LabelSettings),
}

/// The one-button bundle for the hand workshop, above the tabs.
fn workshop_strip(
    ui: &mut egui::Ui,
    paper: &mut novo_layout::template::Paper,
    check: &mut [String; 3],
    act: &mut Option<Act>,
    stale: Option<&str>,
) {
    use novo_layout::template::Paper;
    ui.horizontal_wrapped(|ui| {
        if novo_theme::widgets::primary_button(ui, "Print for the bench").clicked()
        {
            *act = Some(Act::ExportWorkshop);
        }
        for p in [Paper::A4, Paper::A3] {
            ui.selectable_value(paper, p, p.name())
                .on_hover_text("Paper for the drilling templates");
        }
        if ui
            .button("Work cards (PDF)")
            .on_hover_text(super::WORKPACK_HINT)
            .clicked()
        {
            *act = Some(Act::Run("export.workpack"));
        }
        ui.menu_button("More", |ui| {
            if ui
                .button("Bench packet (PDF)")
                .on_hover_text(super::BENCH_PACKET_HINT)
                .clicked()
            {
                *act = Some(Act::ExportPacket);
                ui.close();
            }
            if ui
                .button("Preview templates")
                .on_hover_text("See how each mounting plate is cut into template pages")
                .clicked()
            {
                *act = Some(Act::PreviewWorkshop);
                ui.close();
            }
        });
        super::window_help::note(
            ui,
            "Print for the bench writes one folder next to the project (Documents\\KoperCAD until the project is saved), in working order: print scale check, drilling templates and drill plans, work cards, labels, kitting list, and the bench packet (cover, build order, cut list, ferrules, a tick sheet per schematic page, terminal plans). More has the single PDFs.",
        );
    });
    if let Some(note) = stale {
        ui.label(
            egui::RichText::new(note)
                .strong()
                .color(crate::theme::ui_palette().warning),
        );
    }
    egui::CollapsingHeader::new("Calibrate printer")
        .default_open(!check[0].trim().is_empty() || !check[1].trim().is_empty())
        .show(ui, |ui| print_check(ui, check, act));
}

/// One thing the printed bench output cannot be trusted on yet.
#[derive(Debug, PartialEq)]
pub(super) struct Gap {
    pub(super) text: String,
    /// Button label and the command that starts the fix, if one exists.
    pub(super) fix: Option<(String, &'static str)>,
    /// Longer reasoning, shown behind a "?" and not on the line.
    pub(super) detail: Option<&'static str>,
}

impl Gap {
    /// The short name the triangle chip carries; the sentence is in its popover.
    pub(super) fn title(&self) -> &'static str {
        let t = &self.text;
        if t.starts_with("No mounting plate") {
            "No mounting plate"
        } else if t.contains("no number") {
            "Wires without number"
        } else if t.contains("no cross-section") {
            "Wires without size"
        } else if t.contains("no ferrule") {
            "Ferrules switched off"
        } else if t.contains("estimates") {
            "Lengths estimated"
        } else {
            "Not ready to print"
        }
    }

    /// The fix as `(button label, command)` with the label borrowed.
    pub(super) fn fix_pair(&self) -> Option<(&str, &'static str)> {
        self.fix
            .as_ref()
            .map(|(label, command)| (label.as_str(), *command))
    }
}

/// `1 of 1 wire to cut has`, `3 of 25 wires to cut have`: the start of a
/// sentence about the wires to cut that lack something.
fn lacking(k: usize, total: usize) -> String {
    format!(
        "{k} of {} to cut {}",
        novo_reports::count_text(total, "wires"),
        if k == 1 { "has" } else { "have" }
    )
}

/// What is missing before the bench output can be trusted: wires without a
/// number or a cross-section, ends that get no ferrule, lengths that are
/// estimates, and no mounting plate (nothing is routed without one).
pub(super) fn readiness(jobs: &[WireCutJob], has_plate: bool) -> Vec<Gap> {
    let mut out = Vec::new();
    let count = |f: &dyn Fn(&WireCutJob) -> bool| jobs.iter().filter(|j| f(j)).count();
    if !has_plate {
        out.push(Gap {
            text: "No mounting plate: nothing is routed, every length is an estimate".into(),
            fix: Some(("Open Cabinet".into(), "view.cabinet")),
            detail: None,
        });
    }
    let unnumbered = count(&|j| j.number.trim().is_empty());
    if unnumbered > 0 {
        out.push(Gap {
            text: format!(
                "{} no number, so their labels and flags are blank",
                lacking(unnumbered, jobs.len())
            ),
            fix: Some(("Number wires".into(), "wires.number")),
            detail: None,
        });
    }
    let no_size = count(&|j| j.cross_section_mm2.is_none());
    if no_size > 0 {
        out.push(Gap {
            text: format!(
                "{} no cross-section",
                lacking(no_size, jobs.len())
            ),
            fix: Some((
                format!("Size {}", novo_reports::count_text(no_size, "wires")),
                "wires.autopilot",
            )),
            detail: Some(
                "Wires without a cross-section get no ferrule and sit in one group. Autopilot proposes the sizes from the protective devices and the ampacity tables (planning values), with a reason each; you accept or change them.",
            ),
        });
    }
    let (_, off) = novo_reports::ends_without_ferrule(jobs);
    if off > 0 {
        out.push(Gap {
            text: format!("{off} wire ends are set to have no ferrule"),
            fix: None,
            detail: None,
        });
    }
    if has_plate {
        let estimates = count(&|j| is_estimate(&j.basis));
        if estimates > 0 {
            out.push(Gap {
                text: format!(
                    "{estimates} lengths are estimates (~): route the wires through ducts"
                ),
                fix: Some(("Open Cabinet".into(), "view.cabinet")),
                detail: None,
            });
        }
    }
    out
}

fn readiness_strip(ui: &mut egui::Ui, gaps: &[Gap], act: &mut Option<Act>) {
    if gaps.is_empty() {
        return;
    }
    novo_theme::widgets::section_label(ui, "Before you print");
    for gap in gaps {
        ui.horizontal_wrapped(|ui| {
            let detail = match gap.detail {
                Some(more) => format!("{}\n\n{more}", gap.text),
                None => gap.text.clone(),
            };
            novo_theme::widgets::flag_chip(ui, false, gap.title(), &detail);
            if let Some((label, command)) = gap.fix_pair()
                && novo_theme::widgets::primary_button(ui, label).clicked()
            {
                *act = Some(Act::Run(command));
            }
        });
    }
    ui.add_space(6.0);
}

fn cut_tab(
    ui: &mut egui::Ui,
    state: &mut BenchState,
    rules: &novo_routing::WireRules,
    act: &mut Option<Act>,
) {
    let Some(cache) = state.cache.as_ref().filter(|_| state.standard.is_valid()) else {
        novo_theme::widgets::flag_chip(
            ui,
            false,
            "Ferrule standard invalid",
            "The ferrule standard is not valid: fix it on the Ferrules tab",
        );
        return;
    };
    let jobs = &cache.jobs;
    if jobs.is_empty() {
        ui.weak("No wires to cut yet: connect two device pins");
        return;
    }
    let metres = novo_reports::hookup_cut_mm(jobs) / 1000.0;

    let estimates = jobs.iter().filter(|j| is_estimate(&j.basis)).count();
    let groups = jobs
        .windows(2)
        .filter(|w| w[0].cross_section_mm2 != w[1].cross_section_mm2 || w[0].colour != w[1].colour)
        .count()
        + 1;
    ui.label(format!(
        "{} in {groups} groups, {metres:.1} m of hookup wire to pull",
        super::count_words::wires(jobs.len())
    ));
    for run in &cache.cables {
        ui.label(format!(
            "Cable {}: {:.1} m to buy{}; {} cut from it",
            run.tag,
            run.metres(),
            if run.stated {
                ""
            } else {
                " (estimated: no length stated)"
            },
            novo_reports::count_text(run.cores, "cores")
        ));
    }
    if estimates > 0 {
        novo_theme::widgets::flag_chip(
            ui,
            false,
            &format!("{estimates} lengths estimated"),
            &format!(
                "{estimates} lengths are estimates and print with a ~: the wire is not routed through a duct, or a device has no pin position. Measure those on the plate."
            ),
        );
    }
    ui.add_space(4.0);
    defaults_row(ui, &mut state.defaults, &cache.unset, act);
    ui.add_space(4.0);
    super::window_help::note(
        ui,
        &format!(
            "Cut length = route + {} mm per end for a ferrule ({} mm from {} mm² for a lug). Change the allowances under Cabinet > Routes.",
            rules.ferrule_mm, rules.lug_mm, rules.lug_from_mm2
        ),
    );
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        if novo_theme::widgets::primary_button(ui, "Export bench cut list (PDF)")
            .on_hover_text("Grouped by size and colour, longest first, with tick boxes")
            .clicked()
        {
            *act = Some(Act::ExportCut);
        }
        if ui
            .button("Machine CSV")
            .on_hover_text("The same wires as one CSV for a wire-processing machine")
            .clicked()
        {
            *act = Some(Act::ExportMachineCsv);
        }
    });
    ui.add_space(6.0);
    cut_table(ui, jobs);
}

/// Sizes and colours are not set by drawing. Says how many wires lack them
/// and fills them in for the wires that have none, nothing else.
fn defaults_row(
    ui: &mut egui::Ui,
    draft: &mut DefaultsDraft,
    unset: &UnsetWires,
    act: &mut Option<Act>,
) {
    if unset.is_complete() {
        return;
    }
    let mut missing = Vec::new();
    if !unset.no_size.is_empty() {
        missing.push(format!(
            "{} no size (no strip length, no ferrule)",
            lacking(unset.connections_no_size, unset.connections)
        ));
    }
    if !unset.no_colour.is_empty() {
        missing.push(format!(
            "{} no colour (blank in the list)",
            lacking(unset.connections_no_colour, unset.connections)
        ));
    }
    novo_theme::widgets::flag_chip(
        ui,
        false,
        "Wire size or colour not set",
        &format!("Not set: {}.", missing.join("; ")),
    );
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.label("Size for wires without one").on_hover_text(
            "A wire to cut counts as sized when any of its drawn pieces has a size; filling in sets every unsized drawn piece",
        );
        // Entry 0 is "choose a size" (none); the sizes follow.
        let mut labels: Vec<String> = vec!["choose a size".to_owned()];
        labels.extend(SIZES_MM2.iter().map(|s| format!("{s} mm²")));
        let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let mut at = draft
            .size_mm2
            .and_then(|s| SIZES_MM2.iter().position(|x| *x == s))
            .map_or(0, |i| i + 1);
        if novo_theme::kit::dropdown(ui, "bench_default_size", &mut at, &label_refs) {
            draft.size_mm2 = at.checked_sub(1).map(|i| SIZES_MM2[i]);
        }
        ui.checkbox(&mut draft.fill_colours, "Colours")
            .on_hover_text(
                "Earth wires get green-yellow, neutral and 0 V blue (IEC 60757); the rest get the colour typed here",
            );
        ui.add_enabled(
            draft.fill_colours,
            egui::TextEdit::singleline(&mut draft.colour)
                .hint_text("BK")
                .desired_width(48.0),
        );
        let size = draft.size_mm2.filter(|_| !unset.no_size.is_empty());
        let colours = draft.fill_colours && !unset.no_colour.is_empty();
        if ui
            .add_enabled(size.is_some() || colours, egui::Button::new("Fill in"))
            .on_hover_text(format!(
                "Sets the size on {} without one and the colour on {} without one. Values you set stay. One undo step",
                novo_reports::count_text(if size.is_some() { unset.no_size.len() } else { 0 }, "drawn wires"),
                novo_reports::count_text(if colours { unset.no_colour.len() } else { 0 }, "drawn wires"),
            ))
            .clicked()
        {
            *act = Some(Act::FillDefaults(WireDefaults {
                size_mm2: size,
                colour: Some(draft.colour.trim().to_owned()).filter(|c| !c.is_empty()),
                fill_colours: colours,
            }));
        }
    });
    explain(
        ui,
        "Size choice",
        "The size is a choice for the bench; the standards check still judges it against the breaker.",
    );
}

/// The wires to cut, in the order of the printed list (size and colour
/// groups, longest first), so they can be checked before printing.
fn cut_table(ui: &mut egui::Ui, jobs: &[WireCutJob]) {
    // The columns are narrow: a prefix that most ends share is said once above, or From and
    // To read as the same "=A1+C..." (PW-C-091).
    let shared = shared_prefix(jobs);
    if let Some(prefix) = &shared {
        ui.weak(format!(
            "From and To are in {prefix} unless they say otherwise."
        ));
    }
    let col = |header: &str, align| TableColumn {
        header: header.into(),
        align,
    };
    let columns = [
        col("Wire", TableAlign::Left),
        col("mm²", TableAlign::Right),
        col("Colour", TableAlign::Left),
        col("From", TableAlign::Left),
        col("To", TableAlign::Left),
        col("Strip mm", TableAlign::Right),
        col("Cut mm", TableAlign::Right),
        col("Basis", TableAlign::Left),
        col("Bundle", TableAlign::Left),
        col("Track", TableAlign::Left),
    ];
    let bar = ui.spacing().scroll.allocated_width() + 4.0;
    let widths = column_widths_min(
        ui.available_width() - bar,
        &[1.4, 0.8, 1.2, 3.0, 3.0, 1.2, 1.4, 1.6, 1.1, 1.3],
        &header_min_widths(ui, &columns),
    );
    table_header(ui, &columns, &widths, None);
    egui::ScrollArea::vertical()
        .id_salt("bench_cut_rows")
        .auto_shrink([false, false])
        .min_scrolled_height(260.0)
        .show_rows(ui, ROW_HEIGHT + 1.0, jobs.len(), |ui, range| {
            for i in range {
                let j = &jobs[i];
                let mut texts = cut_row_texts(j).to_vec();
                texts.insert(5, strip_text(j));
                if let Some(prefix) = &shared {
                    for end in [3, 4] {
                        if let Some(short) = without_prefix(&texts[end], prefix) {
                            texts[end] = short;
                        }
                    }
                }
                let cells: Vec<TableCell<'_>> = texts
                    .iter()
                    .enumerate()
                    .map(|(c, text)| TableCell {
                        text,
                        numeric: matches!(c, 1 | 5 | 6),
                    })
                    .collect();
                let state = if is_estimate(&j.basis) {
                    RowState::Flagged
                } else {
                    RowState::Normal
                };
                table_row(ui, &columns, &widths, &cells, state, ("bench_cut", i));
            }
        });
}

/// The plant and location (`=A1+CAB`) that more than half of the wire ends share.
fn shared_prefix(jobs: &[WireCutJob]) -> Option<String> {
    let mut count: std::collections::BTreeMap<String, usize> = Default::default();
    let mut ends = 0;
    for j in jobs {
        let texts = cut_row_texts(j);
        for text in [&texts[3], &texts[4]] {
            ends += 1;
            if let Some((prefix, _)) = text.split_once('-')
                && prefix.starts_with(['=', '+'])
            {
                *count.entry(prefix.to_owned()).or_default() += 1;
            }
        }
    }
    count
        .into_iter()
        .max_by_key(|(_, n)| *n)
        .filter(|(_, n)| *n * 2 > ends)
        .map(|(prefix, _)| prefix)
}

/// `=A1+CAB-F1:2` without `=A1+CAB`: `-F1:2`. `None` when it is somewhere else.
fn without_prefix(end: &str, prefix: &str) -> Option<String> {
    end.strip_prefix(prefix)
        .filter(|rest| rest.starts_with('-'))
        .map(str::to_owned)
}

/// What to strip at each end, `end A / end B` in millimetres (R2B36-2).
fn strip_text(j: &WireCutJob) -> String {
    let mm = |v: Option<f64>| v.map_or_else(|| "-".to_owned(), |v| format!("{v}"));
    format!("{} / {}", mm(j.end_a.strip_mm), mm(j.end_b.strip_mm))
}

/// The nine cells of one cut-list row: wire, mm², colour, from, to, cut
/// length (`~` when it is an estimate), basis, bundle (`B2 #3`) and track. Missing values show `-` or `?`.
pub(super) fn cut_row_texts(j: &WireCutJob) -> [String; 9] {
    let or_dash = |s: &str| {
        if s.is_empty() {
            "-".to_owned()
        } else {
            s.to_owned()
        }
    };
    [
        or_dash(&j.number),
        j.cross_section_mm2
            .map_or_else(|| "?".to_owned(), |v| format!("{v}")),
        or_dash(&j.colour),
        j.end_a.designation.clone(),
        j.end_b.designation.clone(),
        format!(
            "{}{:.0}",
            if is_estimate(&j.basis) { "~" } else { "" },
            j.cut_mm
        ),
        j.basis.clone(),
        j.bundle_text().unwrap_or_else(|| "-".to_owned()),
        j.track.clone(),
    ]
}

fn ferrule_tab(
    ui: &mut egui::Ui,
    state: &mut BenchState,
    stored: &FerruleStandard,
    act: &mut Option<Act>,
) {
    ui.horizontal(|ui| {
        novo_theme::widgets::section_label(ui, "Ferrule standard");
        super::window_help::note(
            ui,
            "Colour, contact length, overall length, crimp profile and tool die per cross-section. The default is the KoperCAD default colour set, as ferrules are commonly sold; makers differ, above 16 mm² in particular. Edit it to match your stock.",
        );
    });
    let mut remove = None;
    egui::Grid::new("bench_standard")
        .num_columns(7)
        .spacing([8.0, 3.0])
        .show(ui, |ui| {
            ui.weak("mm²");
            ui.weak("Colour");
            ui.weak("Contact mm");
            ui.weak("Total mm");
            ui.weak("Crimp");
            ui.weak("Die / setting");
            ui.label("");
            ui.end_row();
            for (i, size) in state.standard.sizes.iter_mut().enumerate() {
                ui.add(
                    novo_theme::kit::NumberField::new(&mut size.mm2)
                        .step(0.05)
                        .range(0.0..=300.0)
                        .decimals(2)
                        .width(64.0),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut size.colour)
                        .desired_width(90.0)
                        .min_size(egui::vec2(72.0, 0.0)),
                );
                ui.add(
                    novo_theme::kit::NumberField::new(&mut size.length_mm)
                        .step(0.5)
                        .range(0.0..=60.0)
                        .decimals(1)
                        .width(64.0),
                );
                let mut total = size.total_mm.unwrap_or(0.0);
                if ui
                    .add_drag(
                        egui::DragValue::new(&mut total)
                            .speed(0.5)
                            .range(0.0..=120.0)
                            .max_decimals(1)
                            .custom_formatter(|v, _| {
                                if v == 0.0 {
                                    "-".to_owned()
                                } else {
                                    format!("{v}")
                                }
                            }),
                    )
                    .on_hover_text("Overall length with the collar. - means not stated")
                    .changed()
                {
                    size.total_mm = (total > 0.0).then_some(total);
                }
                let crimps = novo_reports::CrimpProfile::ALL.map(|p| (p, p.text()));
                let labels = crimps.map(|c| c.1);
                let mut at = crimps.iter().position(|c| c.0 == size.crimp).unwrap_or(0);
                if novo_theme::kit::dropdown_sized(ui, ("bench_crimp", i), &mut at, &labels, 80.0).1
                {
                    size.crimp = crimps[at].0;
                }
                ui.add(
                    egui::TextEdit::singleline(&mut size.die)
                        .desired_width(90.0)
                        .hint_text("tool die"),
                );
                if ui
                    .small_button("x")
                    .on_hover_text("Remove this size")
                    .clicked()
                {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
    if let Some(i) = remove {
        state.standard.sizes.remove(i);
    }
    ui.horizontal_wrapped(|ui| {
        if ui.small_button("Add size").clicked() {
            state.standard.sizes.push(FerruleSize {
                mm2: 0.0,
                colour: String::new(),
                length_mm: 10.0,
                crimp: Default::default(),
                die: String::new(),
                total_mm: None,
            });
        }
        if ui.small_button("Sort").clicked() {
            state.standard.sort();
        }
        if ui.small_button("Reset to default").clicked() {
            state.standard = FerruleStandard::default();
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Spares");
        ui.add(
            novo_theme::kit::NumberField::new(&mut state.standard.spare_percent)
                .range(0.0..=100.0)
                .unit("%"),
        );
        ui.label("Twin ferrules up to");
        ui.add(
            novo_theme::kit::NumberField::new(&mut state.standard.twin_to_mm2)
                .range(0.0..=50.0)
                .unit("mm²"),
        )
        .on_hover_text("Where two wires of one size end on one clamp. 0 turns twins off");
    });
    let valid = state.standard.is_valid();
    if !valid {
        novo_theme::widgets::flag_chip(
            ui,
            false,
            "Ferrule sizes invalid",
            "Each size must be listed once, above zero, with a contact length above zero and an overall length (if set) at least as long as the contact length",
        );
    }
    if valid && state.standard.sizes.iter().any(|s| s.mm2 == 0.0) {
        ui.weak("The new size has no mm² yet: type one, or remove the row with x");
    }
    ui.add_space(8.0);
    novo_theme::widgets::section_label(ui, "To crimp");
    match &state.cache {
        Some(cache) if valid => {
            let counts = ferrule_counts(&cache.jobs, &state.standard);
            if counts.is_empty() {
                ui.weak("No ferrules yet: connect two device pins and set the wire sizes");
            }
            for c in &counts {
                ui.label(format!(
                    "{} {}  {}  {} {}  x {} (prepare {})",
                    c.ferrule,
                    if c.twin { "twin" } else { "" },
                    c.colour,
                    c.crimp.map(novo_reports::CrimpProfile::text).unwrap_or(""),
                    c.die,
                    c.pieces,
                    with_spares(c.pieces, state.standard.spare_percent)
                ));
            }
        }
        _ => {}
    }
    if let Some(cache) = state.cache.as_ref().filter(|_| valid) {
        let lugs: Vec<_> = novo_reports::crimp_list(&cache.jobs, &state.standard)
            .into_iter()
            .filter(|c| c.kind != novo_reports::TerminationKind::Ferrule)
            .collect();
        if !lugs.is_empty() {
            novo_theme::widgets::section_label(ui, "Lugs to crimp");
            for c in &lugs {
                ui.label(format!(
                    "{} {}  x {} (prepare {})",
                    c.kind.label(),
                    c.size,
                    c.pieces,
                    c.to_prepare
                ));
            }
        }
    }
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        let changed = state.standard != *stored;
        if ui
            .add_enabled(valid && changed, egui::Button::new("Save to project"))
            .on_hover_text("Keep this standard in the project file (one undo step)")
            .clicked()
        {
            *act = Some(Act::SaveStandard(state.standard.clone()));
        }
        if ui
            .add_enabled_ui(valid, |ui| {
                novo_theme::widgets::primary_button(ui, "Export ferrule table (PDF)")
            })
            .inner
            .clicked()
        {
            *act = Some(Act::ExportFerrules);
        }
        if changed {
            ui.weak("not saved yet");
        }
    });
}

fn label_tab(
    ui: &mut egui::Ui,
    state: &mut BenchState,
    stored: &LabelSettings,
    act: &mut Option<Act>,
) {
    novo_theme::widgets::section_label(ui, "Print which labels");
    ui.horizontal_wrapped(|ui| {
        for (kind, title) in [
            ("wires", "Wire flags"),
            ("cuts", "Cut pieces"),
            ("terminals", "Terminals"),
            ("devices", "Devices"),
            ("enclosures", "Enclosures"),
            ("cables", "Cables"),
        ] {
            let count = state
                .cache
                .as_ref()
                .and_then(|c| c.labels.section(kind))
                .map_or(0, |s| s.rows.len());
            let mut on = state.labels.kinds.iter().any(|k| k == kind);
            if ui.checkbox(&mut on, format!("{title} ({count})")).changed() {
                state.labels.kinds.retain(|k| k != kind);
                if on {
                    state.labels.kinds.push(kind.to_owned());
                }
            }
        }
    });
    ui.add_space(4.0);
    novo_theme::widgets::section_label(ui, "Label stock");
    let name = state.labels.stock.name();
    // Tall enough for every stock (sheets and the five tapes) without scrolling.
    let presets = stock_presets();
    let owned: Vec<String> = presets.iter().map(|p| p.name().to_owned()).collect();
    let names: Vec<&str> = owned.iter().map(String::as_str).collect();
    let current = presets.iter().position(|p| *p == state.labels.stock);
    if current.is_none() {
        // A stock outside the presets keeps its name visible.
        ui.weak(name);
    }
    let mut at = current.unwrap_or(0);
    if novo_theme::kit::dropdown_sized(ui, "bench_stock", &mut at, &names, 240.0).1 {
        state.labels.stock = presets[at].clone();
    }
    match &mut state.labels.stock {
        LabelStock::Sheet(g) => sheet_fields(ui, g),
        LabelStock::Tape(t) => tape_fields(ui, t),
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Copies of each");
        novo_theme::kit::count_field(ui, &mut state.labels.copies, "", 1..=99)
            .on_hover_text("1 to 99. A higher number typed here is set to 99.");
        if state.labels.copies >= 99 {
            ui.weak("99 is the most");
        }
        if matches!(state.labels.stock, LabelStock::Sheet(_)) {
            ui.label("Start at label");
            novo_theme::kit::count_field(ui, &mut state.labels.start_slot, "", 1..=999)
                .on_hover_text(
                    "Continue on a partly used sheet: the first free sticker, counted row by \
                     row. 1 to 999; a higher number is set to 999.",
                );
            if state.labels.start_slot >= 999 {
                ui.weak("999 is the most");
            }
        }
    });
    ui.collapsing("Printer fit", |ui| {
        ui.checkbox(
            &mut state.labels.outlines,
            "Test print: draw a line around every label",
        );
        ui.horizontal_wrapped(|ui| {
            ui.label("Shift");
            ui.add(
                novo_theme::kit::NumberField::new(&mut state.labels.offset_x)
                    .step(0.1)
                    .range(-20.0..=20.0)
                    .unit("mm across"),
            );
            ui.add(
                novo_theme::kit::NumberField::new(&mut state.labels.offset_y)
                    .step(0.1)
                    .range(-20.0..=20.0)
                    .unit("mm down"),
            );
        });
        explain(ui, "Print at 100%, not fit to page", "Print at 100% (actual size), not fit to page. Test on plain paper and hold it against the sheet to the light.");
    });
    let valid = state.labels.is_valid();
    if !valid {
        novo_theme::widgets::flag_chip(
            ui,
            false,
            "Labels do not fit the sheet",
            "The label sizes do not fit the sheet: check the sheet fields",
        );
    }
    if let (Some(cache), true) = (&state.cache, valid) {
        let items = label_items(&cache.labels, &state.labels.kinds);
        let run = layout_labels(&items, &state.labels);
        if run.pages.is_empty() {
            ui.weak("No labels for the chosen kinds yet");
        } else {
            ui.label(format!(
                "{} on {}",
                super::count_words::count(run.labels, "label", "labels"),
                if run.per_page > 1 {
                    super::count_words::count(run.pages.len(), "sheet", "sheets")
                } else {
                    super::count_words::count(run.pages.len(), "piece of tape", "pieces of tape")
                }
            ));
        }
        if run.too_small > 0 {
            novo_theme::widgets::flag_chip(
                ui,
                false,
                &format!("{} labels under 2 mm", run.too_small),
                &format!(
                    "{} labels have text under 2 mm: choose bigger labels or wider tape",
                    run.too_small
                ),
            );
        }
    }
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        let changed = state.labels != *stored;
        if ui
            .add_enabled(valid && changed, egui::Button::new("Save to project"))
            .clicked()
        {
            *act = Some(Act::SaveLabels(state.labels.clone()));
        }
        if ui
            .add_enabled_ui(valid, |ui| {
                novo_theme::widgets::primary_button(ui, "Export label sheets (PDF)")
            })
            .inner
            .clicked()
        {
            *act = Some(Act::ExportLabels);
        }
        if ui
            .button("P-touch CSV")
            .on_hover_text("One file per kind for Brother P-touch Editor (tab separated)")
            .clicked()
        {
            *act = Some(Act::ExportLabelsCsv);
        }
    });
}

fn sheet_fields(ui: &mut egui::Ui, g: &mut SheetGrid) {
    ui.collapsing("Sheet sizes", |ui| {
        let before = g.clone();
        egui::Grid::new("bench_sheet")
            .num_columns(4)
            .spacing([8.0, 3.0])
            .show(ui, |ui| {
                let mm = |ui: &mut egui::Ui, v: &mut f64| {
                    ui.add(
                        novo_theme::kit::NumberField::new(v)
                            .step(0.1)
                            .range(0.0..=500.0)
                            .unit("mm"),
                    );
                };
                ui.label("Columns");
                novo_theme::kit::count_field(ui, &mut g.cols, "", 1..=50);
                ui.label("Rows");
                novo_theme::kit::count_field(ui, &mut g.rows, "", 1..=100);
                ui.end_row();
                ui.label("Label width");
                mm(ui, &mut g.label_w);
                ui.label("Label height");
                mm(ui, &mut g.label_h);
                ui.end_row();
                ui.label("Left margin");
                mm(ui, &mut g.left);
                ui.label("Top margin");
                mm(ui, &mut g.top);
                ui.end_row();
                ui.label("Pitch across");
                mm(ui, &mut g.pitch_x);
                ui.label("Pitch down");
                mm(ui, &mut g.pitch_y);
                ui.end_row();
            });
        ui.weak("Pitch is the distance from one label's corner to the next (label plus gap).");
        if *g != before {
            g.name = "Custom A4 sheet".to_owned();
        }
    });
}

fn tape_fields(ui: &mut egui::Ui, t: &mut TapeStock) {
    ui.horizontal_wrapped(|ui| {
        let mut auto = t.length_mm.is_none();
        if ui.checkbox(&mut auto, "Length follows the text").changed() {
            t.length_mm = if auto { None } else { Some(40.0) };
        }
        if let Some(len) = &mut t.length_mm {
            ui.add(
                novo_theme::kit::NumberField::new(len)
                    .range(5.0..=300.0)
                    .unit("mm"),
            );
        }
    });
    explain(
        ui,
        "Label tape",
        "One label per page, as wide as the tape. Print it from the printer's driver at the tape size.",
    );
}

/// Parses a length typed in millimetres; a comma works as the decimal mark.
fn typed_mm(text: &str) -> Option<f64> {
    text.trim().replace(',', ".").parse().ok()
}

/// The print check: the page to print first, and what to do with the sides
/// of its square once measured.
fn print_check(ui: &mut egui::Ui, check: &mut [String; 3], act: &mut Option<Act>) {
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Print scale check (PDF)")
            .on_hover_text(super::SCALE_CHECK_HINT)
            .clicked()
        {
            *act = Some(Act::ExportScaleCheck);
        }
        ui.label("Printed square measures");
        for (i, text) in check.iter_mut().take(2).enumerate() {
            let name = if i == 0 {
                "Square width"
            } else {
                "Square height"
            };
            let response = ui.add(
                egui::TextEdit::singleline(text)
                    .desired_width(48.0)
                    .hint_text(if i == 0 { "width" } else { "height" }),
            );
            // Named for screen readers and the QA harness (the hint is not a label).
            response
                .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, name));
            ui.label(if i == 0 { "x" } else { "mm" });
        }
        ui.label("printed at");
        let response = ui.add(egui::TextEdit::singleline(&mut check[2]).desired_width(40.0));
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Printed at percent")
        });
        ui.label("%");
    });
    if let (Some(w), Some(h), Some(at)) = (
        typed_mm(&check[0]),
        typed_mm(&check[1]),
        typed_mm(&check[2]),
    ) {
        let advice = novo_layout::cutout_cards::scale_advice(w, h, at);
        ui.label(advice.sentence());
    } else if !check[0].trim().is_empty() || !check[1].trim().is_empty() {
        ui.weak("Type both sides of the square in millimetres and the scale you printed at.");
    }
}

/// A small heading whose explanation goes behind the window's one "?".
fn explain(ui: &mut egui::Ui, label: &str, text: &str) {
    novo_theme::widgets::section_label(ui, label);
    super::window_help::note(ui, text);
}

#[cfg(test)]
mod tests {
    mod bench;
    mod packet;

    #[test]
    fn a_tag_loses_only_the_shared_place() {
        let short = super::without_prefix("=A1+CAB-F1:2", "=A1+CAB");
        assert_eq!(short.as_deref(), Some("-F1:2"));
        assert_eq!(super::without_prefix("=A1+CAB2-F1:2", "=A1+CAB"), None);
        assert_eq!(super::without_prefix("=A1+FLD-M1:U1", "=A1+CAB"), None);
    }
}
