//! Handover package: one command writes the customer folder
//! `<project> handover <date>` next to the project:
//!
//! | File | What |
//! | --- | --- |
//! | `0 Contents.pdf` | what is in the folder, and what is exact or estimated |
//! | `1 Drawing set.pdf` | every page, through the last print setup, with the design checks if any are open |
//! | `1 Plot set <name>.pdf` | one per saved plot set, with its own paper and scale |
//! | `2 Revisions.pdf` | the issued revisions |
//! | `3 Parts list.pdf`, `4 Wire list.pdf`, `5 Terminal plan.pdf`, `6 Cable schedule.pdf` | the generated lists |
//! | `7 Commissioning record.pdf` | checks, punch items and sign-offs, when commissioning started |
//! | `8 Safety functions.pdf` | when safety functions are defined |
//! | `9 Lists.xlsx` | parts, devices, wires, terminals and cables for Excel |
//! | `10 Review notes.pdf` | the review notes, open and resolved, only when ticked in the question before writing |
//! | `11 Assembly documents.pdf` | the IEC 61439 assembly documents (rating plate data, design and routine verification records), when any assembly data is entered |
//! | `12 Safety documentation.pdf` | risk assessment, requirements, calculation summary and validation records of the safety functions (calculation aid, not a certification), when safety functions or a hazard register exist |
//! | `13 Lineup documents.pdf` | the motor control centre lineup: feeder schedule, section schedule, nameplates, routine test records and busbar schedule (estimates where marked), when the project has motor feeders |
//! | `14 Lineup front view.pdf` | the front elevation of a lineup of two or more cabinet sections, at a standard scale |
//! | `Workshop/` | the workshop pack, when there is a mounting plate or a wire |
//!
//! Every file reuses the export that already exists for it. A file with
//! nothing to say is left out and the contents page names the reason. The
//! contents page is written last, so it describes what really happened.
//! Files of an earlier package in the same folder are replaced.

use std::path::{Path, PathBuf};

use novo_checks::Summary;
use novo_commissioning::Scope;
use novo_core::{AnyId, Project};
use novo_pdf::ReportPdfOptions;
use novo_reports::ReportOutput;
use novo_reports::handover::{
    CommissioningFacts, FileStatus, HandoverFile, HandoverInput, handover_summary, revision_table,
};
use novo_xref::Place;

use eframe::egui;

use super::pdf::write_replacing;
use super::{Level, NovoApp};
use crate::settings::{PdfChoice, PrintChoice};

/// A list of the package: its file, what it is, and the report that fills it.
const LISTS: [(&str, &str, &str, &str); 4] = [
    (
        "3 Parts list.pdf",
        "Parts list (bill of materials)",
        "bom",
        "no parts yet",
    ),
    (
        "4 Wire list.pdf",
        "Wire list with cut lengths",
        "wires",
        "no wires yet",
    ),
    (
        "5 Terminal plan.pdf",
        "Terminal plan of every strip",
        "terminals",
        "no terminal strips",
    ),
    (
        "6 Cable schedule.pdf",
        "Cable schedule",
        "cableschedule",
        "no cables",
    ),
];

/// The reports that go into `9 Lists.xlsx`.
const WORKBOOK: [&str; 5] = ["bom", "devices", "wires", "terminals", "cableschedule"];

/// `<stem> handover <date>` without characters Windows does not allow in a
/// folder name, and without a trailing dot or space, which it also refuses.
fn folder_name(stem: &str, date: &str) -> String {
    let name = format!("{} handover {date}", super::workshop::clean(stem));
    name.trim_end_matches(['.', ' ']).to_owned()
}

/// The fixed names of the package's own files. A rerun removes the ones it
/// no longer writes, so an old file never contradicts the new contents page.
const OWN_FILES: [&str; 15] = [
    "0 Contents.pdf",
    "1 Drawing set.pdf",
    "2 Revisions.pdf",
    "3 Parts list.pdf",
    "4 Wire list.pdf",
    "5 Terminal plan.pdf",
    "6 Cable schedule.pdf",
    "7 Commissioning record.pdf",
    "8 Safety functions.pdf",
    "9 Lists.xlsx",
    "10 Review notes.pdf",
    "11 Assembly documents.pdf",
    "12 Safety documentation.pdf",
    "13 Lineup documents.pdf",
    "14 Lineup front view.pdf",
];

fn is_own_file(name: &str) -> bool {
    OWN_FILES.contains(&name) || (name.starts_with("1 Plot set ") && name.ends_with(".pdf"))
}

fn existing_own_files(folder: &Path) -> std::collections::BTreeSet<String> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| is_own_file(n))
        .collect()
}

/// The Notes line of a package handed over while the checks still have an
/// error or warning, so a reader knows it went out that way.
pub(super) fn open_problems_note(summary: &Summary) -> Option<String> {
    (summary.errors + summary.warnings > 0).then(|| {
        format!(
            "Handed over with open problems: {}. They are listed in the checks appendix of the drawing set.",
            summary.pill_text()
        )
    })
}

/// One open problem in the question before writing.
pub(super) struct AskLine {
    pub(super) error: bool,
    pub(super) message: String,
    /// Where it is drawn; `None` when nothing of it is on a page.
    pub(super) place: Option<Place>,
}

/// What the question before writing shows: the open problems.
pub(crate) struct HandoverAsk {
    summary: Summary,
    /// Every error, then every warning.
    pub(super) lines: Vec<AskLine>,
    /// How many review notes the project has: they are remarks between the
    /// people working on it, so the package leaves them out unless asked.
    notes: usize,
}

impl NovoApp {
    /// The `export.handover` command: writes the package at once when the
    /// design checks have no error or warning and there are no review notes,
    /// else asks first (see [`NovoApp::handover_ask_dialog`]).
    pub(super) fn ask_handover(&mut self) {
        self.ensure_notes_loaded();
        let notes = self.wb.notes.store().map_or(0, |s| s.len());
        self.wb.revisions.handover_notes = false;
        let problems = self.problems();
        let summary = Summary::of(problems);
        if summary.errors + summary.warnings == 0 && notes == 0 {
            self.export_handover();
            return;
        }
        let line = |p: &novo_checks::Problem| AskLine {
            error: p.severity == novo_checks::Severity::Error,
            message: p.message.clone(),
            place: p.page.map(|page| Place {
                page,
                symbol: p.at.iter().find_map(|id| match id {
                    AnyId::Symbol(s) => Some(*s),
                    _ => None,
                }),
            }),
        };
        let mut lines: Vec<AskLine> = problems
            .iter()
            .filter(|p| p.severity != novo_checks::Severity::Info)
            .map(line)
            .collect();
        lines.sort_by_key(|l| !l.error);
        self.wb.revisions.handover = Some(HandoverAsk {
            summary,
            lines,
            notes,
        });
    }

    pub(super) fn handover_ask_dialog(&mut self, ctx: &egui::Context) {
        let Some(ask) = self.wb.revisions.handover.take() else {
            return;
        };
        let (mut fix, mut anyway) = (false, false);
        let mut go: Option<Option<Place>> = None;
        let mut marks: Vec<(&'static str, egui::Rect, &'static str, bool)> = Vec::new();
        let problems = !ask.lines.is_empty();
        let title = if problems {
            "The design still has open problems"
        } else {
            "Hand over the project"
        };
        let modal = super::panel::modal(ctx, "handover_ask", title, [460.0, 0.0], |ui| {
            ui.add_space(4.0);
            if problems {
                let verb = if ask.lines.len() == 1 {
                    "remains"
                } else {
                    "remain"
                };
                // The consequence of handing over stays on screen: it is what the
                // person decides on.
                ui.label(format!(
                    "{} {verb}. Handing over anyway lists them on the contents page and in the drawing set, so the customer would see them.",
                    ask.summary.pill_text()
                ));
                ui.add_space(4.0);
            }
            egui::ScrollArea::vertical()
                .max_height(220.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for line in &ask.lines {
                        ui.horizontal(|ui| {
                            ui.weak(if line.error { "Error" } else { "Warning" });
                            ui.label(&line.message);
                            let label = if line.place.is_some() {
                                "Show"
                            } else {
                                "In Issues"
                            };
                            if ui.link(label).clicked() {
                                go = Some(line.place);
                            }
                        });
                    }
                });
            if ask.notes > 0 {
                ui.add_space(4.0);
                ui.checkbox(
                    &mut self.wb.revisions.handover_notes,
                    format!(
                        "Include the {} review note{} (remarks between the people on the project) as 10 Review notes.pdf",
                        ask.notes,
                        if ask.notes == 1 { "" } else { "s" }
                    ),
                );
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let first = ui.button(if ask.lines.is_empty() {
                    "Cancel"
                } else {
                    "Fix these first"
                });
                marks.push(("handover.fix", first.rect, "Fix these first", false));
                if first.clicked() {
                    fix = true;
                }
                let any = ui.button("Hand over anyway");
                marks.push(("handover.anyway", any.rect, "Hand over anyway", false));
                if any.clicked() {
                    anyway = true;
                }
                ui.weak("Esc cancels");
            });
        });
        for (id, rect, label, clicked) in marks {
            self.anchor_clicked(id, rect, label, clicked);
        }
        if let Some(place) = go {
            // Leave the question so the page can be worked on; the Issues
            // list stays open for the rest.
            self.learn_command("check.problems");
            self.show_issues(false);
            if let Some(place) = place {
                self.jump(place, true);
            }
        } else if fix {
            self.learn_command("check.problems");
            self.show_issues(false);
        } else if anyway {
            self.learn_event(novo_learn::Event::Clicked("handover.anyway".to_owned()));
            self.export_handover();
        } else if !modal.should_close() {
            self.wb.revisions.handover = Some(ask);
        }
    }

    /// Writes the package into `<project> handover <date>` next to the
    /// project file (Documents for an untitled one). Returns the folder.
    pub(super) fn export_handover(&mut self) -> Option<PathBuf> {
        let (dir, stem) = self.export_base()?;
        let folder = dir.join(folder_name(&stem, &super::revisions::today()));
        self.export_handover_to(&folder)
    }

    /// Writes the package into `folder`.
    pub fn export_handover_to(&mut self, folder: &Path) -> Option<PathBuf> {
        let date = super::revisions::today();
        let before = existing_own_files(folder);
        let mut files: Vec<HandoverFile> = Vec::new();
        let note =
            |files: &mut Vec<HandoverFile>, name: &str, what: &str, r: Result<(), String>| {
                files.push(HandoverFile {
                    name: name.to_owned(),
                    what: what.to_owned(),
                    status: match r {
                        Ok(()) => FileStatus::Written,
                        Err(why) => FileStatus::Left(why),
                    },
                });
            };

        // 1. The drawing set: every page, through the print setup last used
        // in the print preview (plain when it was never changed), plus one
        // PDF per saved plot set with that set's own paper and scale.
        let choice = PdfChoice {
            scope: "all".into(),
            ranges: String::new(),
            checks_appendix: true,
            // The notes have a file of their own below.
            review_notes: false,
            ..self.settings.pdf_choice.clone()
        };
        let print = (self.settings.print_choice != PrintChoice::default())
            .then(|| super::print_preview::setup_of(&self.settings.print_choice));
        let drawing = folder.join("1 Drawing set.pdf");
        let r = if self.backend.document()?.project().pages().next().is_none() {
            Err("the project has no pages".to_owned())
        } else {
            let options = self.pdf_options_for(novo_pdf::PageSet::All, &choice, print);
            self.export_options_to(&drawing, &options)
                .map(|_| ())
                .ok_or_else(|| "the PDF could not be written".to_owned())
        };
        note(
            &mut files,
            "1 Drawing set.pdf",
            "Every page of the drawing",
            r,
        );
        for (set, ids) in self.plot_sets_with_pages() {
            let file = format!(
                "1 Plot set {}.pdf",
                super::print_preview::file_part(&set.name)
            );
            let r = self
                .write_plot_set(&set, &ids, &folder.join(&file))
                .map(|_| ())
                .ok_or_else(|| "the PDF could not be written".to_owned());
            note(
                &mut files,
                &file,
                &format!(
                    "Plot set {}: {}",
                    set.name,
                    novo_reports::count_text(ids.len(), "pages")
                ),
                r,
            );
        }

        // 2. Revisions.
        let revisions = revision_table(self.backend.document()?.project());
        let r = self.handover_pdf(&folder.join("2 Revisions.pdf"), &[&revisions], &date);
        note(&mut files, "2 Revisions.pdf", "Issued revisions", r);

        // 3 to 6. The generated lists.
        for (file, what, id, empty) in LISTS {
            let r = match self.handover_report(id) {
                Some(output) if output.row_count() > 0 => {
                    self.handover_pdf(&folder.join(file), &[&output], &date)
                }
                Some(_) => Err(empty.to_owned()),
                None => Err("report not available".to_owned()),
            };
            note(&mut files, file, what, r);
        }

        // 7. Commissioning record.
        self.load_commissioning();
        let facts = self.commissioning_facts();
        let r = match facts {
            Some(f) if f.total > 0 => self
                .write_commissioning_report(
                    novo_pdf::ReportFileFormat::Pdf,
                    &folder.join("7 Commissioning record.pdf"),
                )
                .map(|_| ())
                .ok_or_else(|| "the report could not be written".to_owned()),
            _ => Err("commissioning has not started".to_owned()),
        };
        note(
            &mut files,
            "7 Commissioning record.pdf",
            "Checks, punch items and sign-offs",
            r,
        );

        // 8. Safety functions.
        let has_functions =
            !novo_checks::safety::functions(self.backend.document()?.project()).is_empty();
        let r = if has_functions {
            self.write_safety_report(&folder.join("8 Safety functions.pdf"))
                .map(|_| ())
                .ok_or_else(|| "the report could not be written".to_owned())
        } else {
            Err("no safety functions defined".to_owned())
        };
        note(
            &mut files,
            "8 Safety functions.pdf",
            "Safety functions with performance level (calculation aid)",
            r,
        );

        // 9. The workbook.
        let r = self.handover_workbook(&folder.join("9 Lists.xlsx"));
        note(
            &mut files,
            "9 Lists.xlsx",
            "Parts, devices, wires, terminals and cables for Excel",
            r,
        );

        // 10. Review notes: remarks between the people on the project, so
        // only when the person ticked them in the question before writing.
        self.ensure_notes_loaded();
        let include_notes = std::mem::take(&mut self.wb.revisions.handover_notes);
        let notes_table = {
            let project = self.backend.document()?.project();
            self.wb
                .notes
                .store()
                .filter(|s| include_notes && !s.is_empty())
                .map(|s| {
                    novo_revisions::notes_table(project, s, &novo_revisions::NoteFilter::default())
                })
        };
        let r = match &notes_table {
            Some(table) => self.handover_pdf(&folder.join("10 Review notes.pdf"), &[table], &date),
            None if include_notes => Err("no review notes".to_owned()),
            None => Err("review notes are internal unless ticked".to_owned()),
        };
        note(
            &mut files,
            "10 Review notes.pdf",
            "Comments left on pages and objects, open and resolved",
            r,
        );

        // 11. Assembly documents: only when assembly data was entered.
        let (has_assembly, unit) = {
            let project = self.backend.document()?.project();
            let units = novo_checks::assembly::store::routine_units(project);
            let serial = novo_checks::assembly::store::read_ratings(project)
                .entered("serial")
                .map(str::to_owned);
            (
                project
                    .info()
                    .properties
                    .keys()
                    .any(|k| k.starts_with("assembly.")),
                units.into_iter().next().or(serial).unwrap_or_default(),
            )
        };
        let r = if has_assembly {
            self.write_assembly_doc(&folder.join("11 Assembly documents.pdf"), &unit)
                .map(|_| ())
                .ok_or_else(|| "the sheet could not be written".to_owned())
        } else {
            Err("no assembly data entered".to_owned())
        };
        note(
            &mut files,
            "11 Assembly documents.pdf",
            "IEC 61439 assembly documents: rating plate data, verification records (calculation and record, not a declaration of conformity)",
            r,
        );

        // 12. Safety documentation: when functions or a hazard register exist.
        let has_safety_doc = {
            let project = self.backend.document()?.project();
            !novo_checks::safety_doc::pack::read_pack(project).is_empty()
        };
        let r = if has_safety_doc {
            self.write_safety_doc(&folder.join("12 Safety documentation.pdf"))
                .map(|_| ())
                .ok_or_else(|| "the pack could not be written".to_owned())
        } else {
            Err("no safety functions or hazards".to_owned())
        };
        note(
            &mut files,
            "12 Safety documentation.pdf",
            "Risk assessment, safety requirements, calculation summary and validation records (calculation aid and record, not a certification)",
            r,
        );

        // 13. Lineup documents: when the project has motor feeders (MCC kit lineups).
        let lineup_docs = novo_examples::lineup::documents(self.backend.document()?.project());
        let r = if lineup_docs.is_empty() {
            Err("no motor feeders".to_owned())
        } else {
            let tables: Vec<&ReportOutput> = lineup_docs.iter().collect();
            self.handover_pdf(&folder.join("13 Lineup documents.pdf"), &tables, &date)
        };
        note(
            &mut files,
            "13 Lineup documents.pdf",
            "Feeder, section and busbar schedules, nameplates and routine test records of the lineup (planning values are estimates)",
            r,
        );

        // 14. Lineup front view: two or more cabinet sections with a mounting plate.
        let stem = self.project_name().unwrap_or_default();
        let r = match self.lineup_front_pdf(&stem) {
            Some(bytes) => write_replacing(&folder.join("14 Lineup front view.pdf"), &bytes)
                .map_err(|e| e.to_string()),
            None => Err("fewer than two cabinet sections".to_owned()),
        };
        note(
            &mut files,
            "14 Lineup front view.pdf",
            "Front elevation of the lineup: sections, doors and door devices at a standard scale",
            r,
        );

        // The workshop pack, in a subfolder, when there is something to print.
        let project = self.backend.document()?.project();
        let workshop_wanted = project
            .structures()
            .any(|s| s.enclosure && s.plate.is_some())
            || !novo_reports::wire_cut_jobs(project).is_empty();
        let r = if workshop_wanted {
            self.export_workshop_to(&folder.join("Workshop"))
                .map(|_| ())
                .ok_or_else(|| "the pack could not be written".to_owned())
        } else {
            Err("no mounting plate and no wires".to_owned())
        };
        note(
            &mut files,
            "Workshop (folder)",
            "Drilling templates, cut list, ferrules, labels and assembly checklist",
            r,
        );

        // 0. The contents page, from what happened above.
        let written = files
            .iter()
            .filter(|f| f.status == FileStatus::Written)
            .count();
        let forced = super::flags::jobs::qa_forced_error("export.handover");
        if written == 0 || forced.is_some() {
            self.job_fail(
                "export.handover",
                "Handover is empty",
                Level::Warning,
                forced.unwrap_or_else(|| {
                    "Nothing to put in a handover package yet: draw something first.".to_owned()
                }),
            );
            return None;
        }
        let changed_pages = self.pages_changed_since_latest().len();
        let problems = Some(Summary::of(self.problems()));
        let mut notes = Vec::new();
        notes.extend(problems.as_ref().and_then(open_problems_note));
        let workshop_left = files
            .iter()
            .any(|f| f.name == "Workshop (folder)" && matches!(f.status, FileStatus::Left(_)));
        if workshop_left && folder.join("Workshop").is_dir() {
            notes.push(
                "A Workshop folder from an earlier package is still here and is not part of this one."
                    .to_owned(),
            );
        }
        let input = HandoverInput {
            date: date.clone(),
            files: files.clone(),
            problems,
            commissioning: facts,
            changed_pages,
            notes,
        };
        let contents = handover_summary(self.backend.document()?.project(), &input);
        if let Err(e) = self.handover_pdf(&folder.join("0 Contents.pdf"), &[&contents], &date) {
            self.job_fail(
                "export.handover",
                "Handover not written",
                Level::Error,
                format!("Could not write the contents page: {e}"),
            );
            return None;
        }

        // Files of an earlier run that this run did not write are stale.
        let kept: std::collections::BTreeSet<String> = files
            .iter()
            .filter(|f| f.status == FileStatus::Written)
            .map(|f| f.name.clone())
            .chain(["0 Contents.pdf".to_owned()])
            .collect();
        let stale: Vec<&String> = before.iter().filter(|n| !kept.contains(*n)).collect();
        let mut removed = 0;
        let mut stuck: Vec<String> = Vec::new();
        for name in &stale {
            match std::fs::remove_file(folder.join(name)) {
                Ok(()) => removed += 1,
                Err(e) => stuck.push(format!("{name}: {e}")),
            }
        }
        let replaced = before.iter().filter(|n| kept.contains(*n)).count();
        let workshop_old = files
            .iter()
            .any(|f| f.name == "Workshop (folder)" && matches!(f.status, FileStatus::Left(_)))
            && folder.join("Workshop").is_dir();

        let left: Vec<String> = files
            .iter()
            .filter_map(|f| match &f.status {
                FileStatus::Left(why) => Some(format!("{} ({why})", f.name)),
                FileStatus::Written => None,
            })
            .collect();
        let mut text = format!(
            "Handover package: {} files in {}",
            written + 1,
            folder.display()
        );
        if replaced > 0 {
            text.push_str(&format!(", {replaced} replaced"));
        }
        if removed > 0 {
            text.push_str(&format!(
                ", {removed} removed that an earlier package had and this one has not"
            ));
        }
        text.push_str(". 0 Contents.pdf says what is exact and what is an estimate");
        if !left.is_empty() {
            text.push_str(&format!(". Left out: {}", left.join(", ")));
        }
        if workshop_old {
            text.push_str(". The Workshop folder from an earlier package was kept");
        }
        if !stuck.is_empty() {
            text.push_str(&format!(". Could not remove {}", stuck.join(", ")));
        }
        self.job_ok("export.handover");
        self.message_package(text, folder);
        self.wb.exports.last = Some(folder.to_owned());
        Some(folder.to_owned())
    }

    fn handover_report(&mut self, id: &str) -> Option<ReportOutput> {
        let doc = self.backend.document()?;
        let project: &Project = doc.project();
        self.wb.reports.live(project).get(project, id).cloned()
    }

    /// Writes `outputs` as one report PDF.
    fn handover_pdf(
        &mut self,
        path: &Path,
        outputs: &[&ReportOutput],
        date: &str,
    ) -> Result<(), String> {
        let name = self.project_name().unwrap_or_default();
        let options = ReportPdfOptions {
            title: {
                // Some report titles already start with the project name.
                let title = outputs.first().map_or("", |o| o.title.as_str());
                if title.starts_with(&name) {
                    title.to_owned()
                } else {
                    format!("{name}: {title}")
                }
            },
            footer_right: date.to_owned(),
            language: self.report_translator(),
            ..ReportPdfOptions::default()
        };
        let bytes = novo_pdf::export_report_pdf(outputs, &options);
        write_replacing(path, &bytes).map_err(|e| format!("could not write: {e}"))
    }

    fn handover_workbook(&mut self, path: &Path) -> Result<(), String> {
        let language = self.report_translator();
        let outputs: Vec<ReportOutput> = WORKBOOK
            .iter()
            .filter_map(|id| self.handover_report(id))
            .filter(|o| o.row_count() > 0)
            .map(|o| novo_reports::i18n::translate_output(&o, &language))
            .collect();
        if outputs.is_empty() {
            return Err("nothing to list yet".to_owned());
        }
        let refs: Vec<&ReportOutput> = outputs.iter().collect();
        let bytes = novo_reports::xlsx_bytes(&refs).map_err(|e| e.to_string())?;
        write_replacing(path, &bytes).map_err(|e| format!("could not write: {e}"))
    }

    /// How far commissioning is, or `None` when it never started.
    fn commissioning_facts(&mut self) -> Option<CommissioningFacts> {
        let mode = self.wb.modes.commissioning.as_ref()?;
        if mode.store.is_empty() {
            return None;
        }
        let project = self.backend.document()?.project();
        let p = novo_commissioning::progress(project, &mode.store, Scope::Project);
        let open: Vec<_> = mode
            .store
            .punch_items()
            .filter(|i| !i.state.is_closed())
            .collect();
        Some(CommissioningFacts {
            total: p.total,
            done: p.done(),
            failed: p.failed,
            open_punch: open.len(),
            blocking_punch: open
                .iter()
                .filter(|i| i.severity == novo_commissioning::Severity::Blocking)
                .count(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_name_has_no_characters_windows_refuses() {
        assert_eq!(
            folder_name("Pump: v1/2*?", "2026-10-21"),
            "Pump- v1-2-- handover 2026-10-21"
        );
        assert_eq!(
            folder_name("Plant.", "2026-10-21"),
            "Plant handover 2026-10-21"
        );
        assert!(!folder_name("a<b>c|d\"e", "x").contains(['<', '>', '|', '"', '\\']));
    }

    #[test]
    fn only_the_packages_own_names_are_cleaned_up() {
        assert!(is_own_file("8 Safety functions.pdf"));
        assert!(is_own_file("1 Plot set Issue A3.pdf"));
        assert!(!is_own_file("Notes from the customer.pdf"));
        assert!(!is_own_file("Workshop"));
    }
}

#[cfg(test)]
mod area_tests;
