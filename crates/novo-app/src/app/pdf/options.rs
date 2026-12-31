//! The PDF options dialog: File > Export print > Export PDF with options... asks which
//! pages, bookmarks, links and extras go into the PDF, remembers the answer
//! per user (the settings file under the user's profile) and exports.
//! Export PDF and Export this page as PDF stay one-click with the defaults.

use eframe::egui;
use novo_core::PageId;
use novo_pdf::{PageSet, PrintLanguage};
use std::collections::BTreeSet;
use std::path::PathBuf;

use super::split;
use crate::app::{Level, NovoApp};
use crate::settings::PdfChoice;

/// The dialog while open: the choice being edited and what is wrong with it.
pub(crate) struct PdfOptionsState {
    pub(crate) choice: PdfChoice,
    /// The pages changed since the latest revision, for this revision number of the project.
    pub(crate) changed: Option<(u64, BTreeSet<PageId>)>,
    /// The pattern for the file name while it is typed.
    pub(crate) file_name: Option<String>,
}

/// The language a choice stands for ([`PdfChoice::language`]).
pub(crate) fn language_of(choice: &PdfChoice) -> Option<PrintLanguage> {
    match choice.language.as_str() {
        "" => None,
        "typed" => Some(PrintLanguage::AsTyped),
        text => {
            let code = text.strip_suffix("+typed");
            Some(PrintLanguage::Translated {
                code: code.unwrap_or(text).to_owned(),
                both: code.is_some(),
            })
        }
    }
}

/// The look of the drawing: print style (black on white) or the colours of
/// the canvas without its editing marks.
pub(crate) fn style_of(choice: &PdfChoice) -> novo_canvas::model::ModelStyle {
    match choice.look.as_str() {
        "colour" => novo_canvas::model::ModelStyle {
            paper: true,
            corner_half: 0.0,
            junction_min_px: 0.0,
            pin_joint_min_px: 0.0,
            pin_numbers: true,
            ..Default::default()
        },
        _ => novo_pdf::print_style(),
    }
}

/// Page numbers (1 is the first page) from text such as `1-3, 5, 7-`: a
/// number, a range `a-b`, or `a-` for "to the last page". Separators are
/// commas or semicolons. Returns the numbers sorted, each once, or what is
/// wrong with the text.
pub(crate) fn parse_ranges(text: &str, count: usize) -> Result<Vec<usize>, String> {
    let mut out = std::collections::BTreeSet::new();
    let mut any = false;
    for part in text.split([',', ';']) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        any = true;
        let number = |s: &str| {
            s.trim()
                .parse::<usize>()
                .map_err(|_| format!("`{part}` is not a page number or range"))
        };
        let (from, to) = match part.split_once('-') {
            None => {
                let n = number(part)?;
                (n, n)
            }
            Some((a, b)) if b.trim().is_empty() => (number(a)?, count),
            Some((a, b)) => (number(a)?, number(b)?),
        };
        if from == 0 || to == 0 || from > count || to > count {
            return Err(format!(
                "`{part}` is outside the {count} page{}",
                if count == 1 { "" } else { "s" }
            ));
        }
        if from > to {
            return Err(format!("`{part}` runs backwards"));
        }
        out.extend(from..=to);
    }
    if !any {
        return Err("Type the pages to export, like 1-3, 5".into());
    }
    Ok(out.into_iter().collect())
}

/// The pages `choice` selects, from the project's pages in order and the
/// page on screen.
pub(crate) fn page_set(
    choice: &PdfChoice,
    pages: &[PageId],
    current: Option<PageId>,
    changed: &BTreeSet<PageId>,
) -> Result<PageSet, String> {
    match choice.scope.as_str() {
        "changed" if changed.is_empty() => {
            Err("No page has changed since the last issued revision".to_owned())
        }
        "changed" => Ok(PageSet::Pages(
            pages
                .iter()
                .copied()
                .filter(|p| changed.contains(p))
                .collect(),
        )),
        "current" => current
            .map(|p| PageSet::Pages(vec![p]))
            .ok_or_else(|| "No page is open".to_owned()),
        "ranges" => Ok(PageSet::Pages(
            parse_ranges(&choice.ranges, pages.len())?
                .into_iter()
                .map(|n| pages[n - 1])
                .collect(),
        )),
        _ => Ok(PageSet::All),
    }
}

impl NovoApp {
    /// Opens the dialog with the last choice.
    pub(in crate::app) fn open_pdf_options(&mut self) {
        if self.backend.document().is_none() {
            return;
        }
        self.wb.exports.pdf_options = Some(PdfOptionsState {
            choice: self.settings.pdf_choice.clone(),
            changed: None,
            file_name: None,
        });
    }

    /// Exports with `choice` and remembers it. Says why when the pages
    /// cannot be worked out. The file name follows the pages: the project's
    /// PDF for all of them, `<project> page <name>.pdf` for the one on
    /// screen, `<project> pages <numbers>.pdf` for a selection.
    #[cfg(test)]
    pub(in crate::app) fn export_pdf_with_choice(&mut self, choice: &PdfChoice) -> Option<PathBuf> {
        let (path, set) = self.pdf_choice_target(choice)?;
        self.export_pdf_choice_to(&path, set, choice)
    }

    /// [`Self::export_pdf_with_choice`] for the dialog's button: a big
    /// project is written on a worker thread.
    pub(in crate::app) fn export_pdf_with_choice_in_background(&mut self, choice: &PdfChoice) {
        if split::WAYS.iter().any(|(way, _)| *way == choice.scope) {
            self.export_pdf_parts(choice);
        } else if let Some((path, set)) = self.pdf_choice_target(choice) {
            self.export_pdf_choice_in_background(&path, set, choice);
        }
    }

    /// The file and the page set `choice` stands for; remembers the choice.
    fn pdf_choice_target(&mut self, choice: &PdfChoice) -> Option<(PathBuf, PageSet)> {
        let (pages, current) = {
            let doc = self.backend.document()?;
            let pages: Vec<PageId> = doc
                .project()
                .pages_in_order()
                .iter()
                .map(|p| p.id)
                .collect();
            (pages, self.current_page)
        };
        let changed = match choice.scope.as_str() {
            "changed" => self.pages_changed_since_latest(),
            _ => BTreeSet::new(),
        };
        let set = match page_set(choice, &pages, current, &changed) {
            Ok(set) => set,
            Err(e) => {
                self.job_fail(
                    "export.pdf",
                    "PDF export failed",
                    Level::Warning,
                    format!("Export PDF: {e}"),
                );
                return None;
            }
        };
        self.settings.pdf_choice = PdfChoice {
            stamp: String::new(),
            ..choice.clone()
        };
        let path = match (&set, choice.scope.as_str()) {
            (PageSet::All, _) => self.pdf_path()?,
            (_, scope) => {
                let tail = if scope == "current" {
                    let name = current
                        .and_then(|p| self.backend.document()?.project().page(p))
                        .map(|p| p.name.to_string())?;
                    format!("page {name}")
                } else if scope == "changed" {
                    let latest = self.backend.document()?.project().latest_revision()?;
                    format!("changes since {}", latest.index)
                } else {
                    format!("pages {}", choice.ranges.trim().replace(' ', ""))
                };
                let (dir, stem) = self.pdf_base()?;
                let file = crate::app::workshop::clean(&format!("{stem} {tail}.pdf"));
                self.own_pdf_path(&dir.join(file))
            }
        };
        Some((path, set))
    }

    /// What the texts of the drawing can be printed in; `now` stays in the list when the project
    /// has no such language (the choice is remembered over projects).
    fn printed_languages(&self, now: &str) -> Vec<(String, String)> {
        let mut out = vec![
            (String::new(), "As on screen".to_owned()),
            ("typed".to_owned(), "As typed".to_owned()),
        ];
        if let Some(doc) = self.backend.document() {
            let table = novo_reports::i18n::ProjectTable::of_project(doc.project());
            for l in novo_reports::i18n::languages(&table) {
                if table.language(&l.code).is_some() {
                    out.push((l.code.clone(), l.name.clone()));
                    out.push((
                        format!("{}+typed", l.code),
                        format!("{} and as typed", l.name),
                    ));
                }
            }
        }
        if out.iter().all(|(key, _)| key != now) {
            out.push((now.to_owned(), format!("{now} (not in this project)")));
        }
        out
    }

    pub(in crate::app) fn pdf_options_window(&mut self, ctx: &egui::Context) {
        let Some(mut state) = self.wb.exports.pdf_options.take() else {
            return;
        };
        let pages: Vec<(PageId, String)> = self
            .backend
            .document()
            .map(|d| {
                d.project()
                    .pages_in_order()
                    .iter()
                    .map(|p| (p.id, p.name.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        let ids: Vec<PageId> = pages.iter().map(|(id, _)| *id).collect();
        let now = self
            .backend
            .document()
            .map_or(0, |d| d.project().revision());
        if state.changed.as_ref().is_none_or(|(at, _)| *at != now) {
            state.changed = Some((now, self.pages_changed_since_latest()));
        }
        let none = BTreeSet::new();
        let changed = state.changed.as_ref().map_or(&none, |(_, pages)| pages);
        let latest = self
            .backend
            .document()
            .and_then(|d| d.project().latest_revision())
            .map(|r| r.index.clone());
        let languages = self.printed_languages(&state.choice.language);
        let problem = page_set(&state.choice, &ids, self.current_page, changed).err();
        let has_cabinet = self.view3d_has_cabinet();
        let has_door = self.view3d_door_limit().is_some();
        let has_heat = self.cabinet.heat.solution().is_some();
        let file = self.project_file_stem();
        let named_as = |pattern: &str| {
            self.backend.document().map_or(String::new(), |d| {
                super::file_name::named(
                    d.project(),
                    pattern,
                    &file,
                    &crate::app::revisions::today(),
                )
            })
        };
        let mut file_name = state.file_name.take().unwrap_or_else(|| {
            self.backend
                .document()
                .map_or(String::new(), |d| super::file_name::pattern_of(d.project()))
        });
        let part_files = self.backend.document().map_or(String::new(), |d| {
            split::parts(d.project(), &state.choice.scope)
                .iter()
                .map(|(name, pages)| format!("{} ({})", split::called(name), pages.len()))
                .collect::<Vec<_>>()
                .join(", ")
        });
        let mut file_named = false;
        let mut open = true;
        let mut export = false;
        let mut defaults = false;
        let mut preview = false;
        crate::app::panel::dialog(ctx, "Export PDF", [440.0, 470.0])
            .tall()
            .open(crate::app::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                let c = &mut state.choice;
                ui.strong("Pages");
                const SCOPES: [&str; 5] = ["all", "current", "changed", "ranges", "location"];
                let per_part = |s: &str| split::WAYS.iter().any(|(way, _)| *way == s);
                let mut at = if per_part(&c.scope) {
                    4
                } else {
                    SCOPES.iter().position(|s| *s == c.scope).unwrap_or(0)
                };
                if novo_theme::widgets::segmented(
                    ui,
                    &mut at,
                    &["All pages", "On screen", "Changed", "Pages", "One per part"],
                ) {
                    c.scope = SCOPES[at].into();
                }
                if c.scope == "changed" {
                    ui.weak("List pages made by the program are not judged.");
                    ui.weak(match &latest {
                        None => "No revision is issued yet: File > Revisions".to_owned(),
                        Some(index) => format!(
                            "{} of {} pages changed since revision {index}",
                            changed.len(),
                            pages.len()
                        ),
                    });
                }
                if per_part(&c.scope) {
                    ui.horizontal(|ui| {
                        ui.label("A PDF for each");
                        for (way, name) in split::WAYS {
                            ui.selectable_value(&mut c.scope, way.into(), name);
                        }
                    });
                    ui.weak(&part_files)
                        .on_hover_text("They go in a folder of their own, without the design checks and the 3D picture");
                }
                ui.horizontal(|ui| {
                    let edit = ui.add_enabled(
                        c.scope == "ranges",
                        egui::TextEdit::singleline(&mut c.ranges)
                            .hint_text("1-3, 5, 7-")
                            .desired_width(160.0),
                    );
                    edit.on_hover_text(format!(
                        "Page numbers in the project's order (1 to {}), like 1-3, 5, 7-",
                        pages.len()
                    ));
                });
                ui.add_space(6.0);
                ui.strong("In the PDF");
                ui.checkbox(&mut c.bookmarks, "Bookmarks for pages and devices");
                ui.checkbox(
                    &mut c.links,
                    "Links between a device's parts and between pages",
                );
                ui.checkbox(&mut c.xref_notes, "Cross references next to symbols");
                ui.checkbox(&mut c.title_revisions, "Revision row in the title block");
                ui.checkbox(
                    &mut c.changed_marks,
                    "Mark pages changed since the last revision",
                );
                ui.checkbox(&mut c.checks_appendix, "Design checks after the drawing");
                ui.checkbox(
                    &mut c.review_notes,
                    "Open review notes (bubbles and a list)",
                );
                ui.add_enabled(
                    has_cabinet,
                    egui::Checkbox::new(&mut c.cabinet_picture, "3D picture of the cabinet"),
                )
                .on_hover_text(
                    "A rendered picture of the cabinet from the 3D view, on a page after the \
                     drawing. A render, not to scale",
                );
                if c.cabinet_picture && has_cabinet {
                    ui.horizontal(|ui| {
                        ui.add_space(20.0);
                        ui.label("View");
                        let views: Vec<(String, &str)> = super::three_d::VIEWS
                            .iter()
                            .map(|(key, name)| ((*key).into(), *name))
                            .collect();
                        novo_theme::kit::dropdown_of(
                            ui,
                            "pdf_picture_view",
                            &mut c.picture_view,
                            &views,
                        );
                        ui.add_enabled(
                            has_door,
                            egui::Checkbox::new(&mut c.picture_door, "Door open too"),
                        )
                        .on_hover_text("A second picture with the door open as far as it goes");
                        ui.add_enabled(
                            has_heat,
                            egui::Checkbox::new(&mut c.picture_heat, "Heat picture too"),
                        )
                        .on_hover_text("A picture with the devices coloured by the heat result");
                    });
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("Look");
                    ui.selectable_value(&mut c.look, "black".into(), "Black on white");
                    ui.selectable_value(&mut c.look, "colour".into(), "In colour");
                });
                ui.horizontal(|ui| {
                    ui.label("Texts");
                    novo_theme::kit::dropdown_of(ui, "pdf_language", &mut c.language, &languages);
                })
                .response
                .on_hover_text(
                    "The language of page titles and texts in the drawing. Translations are typed \
                     in File > Project settings > Report languages, under Drawings",
                );
                ui.horizontal(|ui| {
                    ui.label("Stamp");
                    ui.add(
                        egui::TextEdit::singleline(&mut c.stamp)
                            .hint_text("None")
                            .desired_width(150.0),
                    );
                    for word in ["DRAFT", "FOR APPROVAL", "AS BUILT"] {
                        if ui.small_button(word).clicked() {
                            c.stamp = if c.stamp == word { "" } else { word }.into();
                        }
                    }
                })
                .response
                .on_hover_text(
                    "A word printed large and pale behind every page. It is for this export only \
                     and is empty the next time",
                );
                ui.horizontal(|ui| {
                    ui.label("Title");
                    ui.add(
                        egui::TextEdit::singleline(&mut c.title)
                            .hint_text("The project name")
                            .desired_width(240.0),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label("File name");
                    file_named = ui
                        .add(
                            egui::TextEdit::singleline(&mut file_name)
                                .hint_text("{file}")
                                .desired_width(200.0),
                        )
                        .lost_focus();
                    ui.menu_button("Insert", |ui| {
                        for (name, what) in super::file_name::FIELDS {
                            if ui.button(format!("{{{name}}}  {what}")).clicked() {
                                if !file_name.is_empty() && !file_name.ends_with([' ', '-', '_']) {
                                    file_name.push(' ');
                                }
                                file_name.push_str(&format!("{{{name}}}"));
                                file_named = true;
                                ui.close();
                            }
                        }
                    });
                })
                .response
                .on_hover_text("Stored in the project, for every PDF of its drawing");
                let name = named_as(&file_name);
                ui.weak(match state.choice.scope.as_str() {
                    per @ ("function" | "location") => {
                        format!("A folder \"{name} per {per}\" in the output folder")
                    }
                    "current" => format!("{name} page (number).pdf"),
                    "changed" => format!("{name} changes since (revision).pdf"),
                    "pages" => format!("{name} pages (numbers).pdf"),
                    _ => format!("{name}.pdf"),
                });
                ui.add_space(6.0);
                if let Some(p) = &problem {
                    ui.colored_label(ui.visuals().warn_fg_color, p);
                }
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(problem.is_none(), egui::Button::new("Export"))
                        .clicked()
                    {
                        export = true;
                    }
                    if ui.button("Use the defaults").clicked() {
                        defaults = true;
                    }
                    if ui
                        .button("Paper and scale...")
                        .on_hover_text(
                            "Print preview and plot sets: choose the paper, scale, margins and \
                             page numbers and see every sheet before it is written",
                        )
                        .clicked()
                    {
                        preview = true;
                    }
                });
                ui.weak("Your choice is remembered for next time.");
            });
        if file_named {
            self.set_pdf_file_name(&file_name);
        } else {
            state.file_name = Some(file_name);
        }
        if defaults {
            state.choice = PdfChoice::default();
        }
        if preview {
            self.settings.pdf_choice = PdfChoice {
                stamp: String::new(),
                ..state.choice.clone()
            };
            self.learn_command("export.print_preview");
            self.open_print_preview();
            if let Some(preview) = &mut self.wb.exports.print_preview {
                preview.stamp_with(state.choice.stamp.clone());
            }
        }
        if export {
            let choice = state.choice.clone();
            self.export_pdf_with_choice_in_background(&choice);
            return;
        }
        if open {
            self.wb.exports.pdf_options = Some(state);
        }
    }
}
