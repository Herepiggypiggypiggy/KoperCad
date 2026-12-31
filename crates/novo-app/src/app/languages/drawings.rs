//! The "Drawings" half of the Languages window: the second language of what is typed in the
//! drawings, in place of the typed text or under it. The translations go into the project's
//! table, the one the reports use.

use std::collections::BTreeMap;
use std::path::Path;

use eframe::egui;
use novo_canvas::model::{DRAWING_BOTH_KEY, DRAWING_LANGUAGE_KEY, DrawingLanguage, drawing_texts};
use novo_checks::standards::set_info_property;
use novo_core::{Project, Value};
use novo_interop::sheets::{decode_csv, read_grid, write_grid};
use novo_reports::i18n::{LanguageInfo, ProjectTable};
use novo_theme::widgets;

use crate::app::{Level, NovoApp};

/// What the person did in the section.
pub(super) enum Ask {
    /// Show the drawings in this language; `None` as typed.
    Show(Option<String>),
    Both(bool),
    /// The translation of a typed text into the shown language; empty removes it.
    Translate(String, String),
    /// All texts with their translation as a spreadsheet, for a translator.
    SaveList,
    /// The same spreadsheet, filled in.
    ReadList,
}

/// What came out of a translator's list.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct ListRead {
    /// Translations that are new or say something else now.
    pub taken: usize,
    /// Texts of the list that no drawing has any more.
    pub gone: usize,
    /// Texts with a translation that cannot be used, and why.
    pub refused: Vec<String>,
}

/// The rows of a translator's list: the text in the first column, its translation in the second.
pub(super) fn list_rows(rows: &[(String, String)], language: &str) -> Vec<Vec<String>> {
    std::iter::once(vec!["Text".to_owned(), language.to_owned()])
        .chain(rows.iter().map(|(a, b)| vec![a.clone(), b.clone()]))
        .collect()
}

/// Puts the translations of a filled in list into `table`. An empty cell changes nothing.
pub(super) fn take_list(
    list: &[Vec<String>],
    now: &[(String, String)],
    code: &str,
    table: &mut ProjectTable,
) -> ListRead {
    let mut out = ListRead::default();
    // A spreadsheet can change the ends of lines.
    let plain = |t: &str| t.replace("\r\n", "\n").trim().to_owned();
    for row in list.iter().skip(1) {
        let cell = |i: usize| row.get(i).map(|c| plain(c)).unwrap_or_default();
        let (typed, text) = (cell(0), cell(1));
        if typed.is_empty() || text.is_empty() {
            continue;
        }
        let Some((key, had)) = now.iter().find(|(t, _)| plain(t) == typed) else {
            out.gone += 1;
            continue;
        };
        if *had == text {
            continue;
        }
        match table.set(code, key, &text) {
            Ok(()) => out.taken += 1,
            Err(why) => out.refused.push(format!("\"{typed}\": {why}")),
        }
    }
    out
}

/// Every text of the drawings with its translation; empty where there is none.
pub(super) fn texts(project: &Project, table: &ProjectTable, code: &str) -> Vec<(String, String)> {
    let own = table.language(code);
    drawing_texts(project)
        .into_iter()
        .map(|typed| {
            let text = own.and_then(|c| c.get(&typed)).unwrap_or_default();
            (typed.clone(), text.to_owned())
        })
        .collect()
}

pub(super) fn section(
    ui: &mut egui::Ui,
    project: &Project,
    table: &ProjectTable,
    list: &[LanguageInfo],
    only_missing: &mut bool,
    buffers: &mut BTreeMap<String, String>,
) -> Option<Ask> {
    let mut ask = None;
    let now = DrawingLanguage::of_project(project);
    let code = now.as_ref().map(|l| l.code.as_str());
    widgets::section_label(ui, "Language of the drawings");
    ui.horizontal_wrapped(|ui| {
        if widgets::chip(ui, "As typed", code.is_none()).clicked() && code.is_some() {
            ask = Some(Ask::Show(None));
        }
        for l in list {
            let on = code == Some(l.code.as_str());
            if widgets::chip(ui, &l.name, on).clicked() && !on {
                ask = Some(Ask::Show(Some(l.code.clone())));
            }
        }
    });
    let Some(language) = now else {
        ui.weak(
            "The drawings show their texts as they were typed. Pick a second language to type \
             the translations.",
        );
        return ask;
    };
    let mut both = usize::from(language.both);
    ui.horizontal(|ui| {
        ui.label("Show the translation");
        if widgets::segmented(ui, &mut both, &["Instead of the text", "Under the text"]) {
            ask = Some(Ask::Both(both == 1));
        }
    });
    let rows = texts(project, table, &language.code);
    let missing = rows.iter().filter(|(_, t)| t.is_empty()).count();
    if rows.is_empty() {
        ui.weak("There are no texts in the drawings yet: page titles and free texts come here.");
        return ask;
    }
    ui.horizontal(|ui| {
        ui.checkbox(only_missing, "Only missing");
        ui.weak(match missing {
            0 => format!("All {} texts are translated", rows.len()),
            n => format!(
                "{n} of {} texts not translated: they show as typed",
                rows.len()
            ),
        });
    });
    ui.horizontal(|ui| {
        if widgets::ghost_button(ui, "Save list for a translator...")
            .on_hover_text("Every text with its translation, as a spreadsheet")
            .clicked()
        {
            ask = Some(Ask::SaveList);
        }
        if widgets::ghost_button(ui, "Read list back...")
            .on_hover_text("The filled in spreadsheet. An empty cell changes nothing")
            .clicked()
        {
            ask = Some(Ask::ReadList);
        }
    });
    ui.separator();
    let table_height = (ui.available_height() - 150.0).clamp(120.0, 300.0);
    egui::ScrollArea::vertical()
        .id_salt("drawing_language")
        .max_height(table_height)
        .show(ui, |ui| {
            let column = ((ui.available_width() - 24.0) / 2.0).max(120.0);
            egui::Grid::new("drawing_language_rows")
                .num_columns(2)
                .min_col_width(column)
                .striped(true)
                .show(ui, |ui| {
                    for (typed, text) in &rows {
                        if *only_missing && !text.is_empty() {
                            continue;
                        }
                        ui.add(egui::Label::new(typed.replace('\n', " ")).truncate())
                            .on_hover_text(typed);
                        let id = egui::Id::new(("drawing_language_row", typed));
                        let buffer = buffers.entry(format!("drawing:{typed}")).or_default();
                        if !crate::app::inspector::still_typing(ui.ctx(), id) {
                            buffer.clone_from(text);
                        }
                        let response = ui.add(
                            egui::TextEdit::singleline(buffer)
                                .id(id)
                                .hint_text("translation")
                                .desired_width(column),
                        );
                        if response.lost_focus() && buffer != text {
                            ask = Some(Ask::Translate(typed.clone(), buffer.trim().to_owned()));
                        }
                        ui.end_row();
                    }
                });
        });
    ask
}

impl NovoApp {
    pub(in crate::app) fn set_drawing_language(&mut self, code: Option<&str>) {
        let value = code.map(|c| Value::Text(c.to_owned()));
        self.edit_project("Language of the drawings", |tx| {
            set_info_property(tx, DRAWING_LANGUAGE_KEY, value)
        });
    }

    /// Carries out what was asked in the section; an entry that cannot be stored says why.
    pub(super) fn drawing_language_ask(
        &mut self,
        ask: Ask,
        table: &ProjectTable,
    ) -> Option<String> {
        match ask {
            Ask::SaveList => {
                let code = self.drawing_language_code()?;
                if let Some(path) = crate::dialogs::FileDialog::new()
                    .set_title("Save list for a translator")
                    .add_filter("Spreadsheet", &["xlsx"])
                    .set_file_name(format!("texts-{code}.xlsx"))
                    .save_file()
                {
                    self.save_translator_list(&path);
                }
            }
            Ask::ReadList => {
                if let Some(path) = crate::dialogs::FileDialog::new()
                    .set_title("Read the translator's list")
                    .add_filter("Spreadsheet", &["xlsx", "csv"])
                    .pick_file()
                {
                    return self.read_translator_list(&path).err();
                }
            }
            Ask::Show(code) => self.set_drawing_language(code.as_deref()),
            Ask::Both(on) => {
                self.edit_project("Language of the drawings", |tx| {
                    set_info_property(tx, DRAWING_BOTH_KEY, on.then_some(Value::Bool(true)))
                });
            }
            Ask::Translate(typed, text) => {
                let code = self.drawing_language_code()?;
                let mut table = table.clone();
                if text.is_empty() {
                    table.remove(&code, &typed);
                } else if let Err(why) = table.set(&code, &typed, &text) {
                    return Some(format!("\"{typed}\": {why}"));
                }
                self.set_translation_table("Translate a drawing text", &table);
            }
        }
        None
    }

    fn drawing_language_code(&self) -> Option<String> {
        let project = self.backend.document()?.project();
        Some(DrawingLanguage::of_project(project)?.code)
    }

    /// Writes every text of the drawings with its translation as a spreadsheet; the number of texts.
    pub(super) fn save_translator_list(&mut self, path: &Path) -> Option<usize> {
        let project = self.backend.document()?.project();
        let table = ProjectTable::of_project(project);
        let code = DrawingLanguage::of_project(project)?.code;
        let name = (novo_reports::i18n::languages(&table).into_iter())
            .find(|l| l.code == code)
            .map_or_else(|| code.clone(), |l| l.name);
        let rows = texts(project, &table, &code);
        let written = write_grid(&list_rows(&rows, &name))
            .map_err(|e| e.to_string())
            .and_then(|bytes| {
                crate::app::pdf::write_replacing(path, &bytes).map_err(|e| e.to_string())
            });
        match written {
            Ok(()) => {
                let said = format!("Wrote {} ({} texts)", path.display(), rows.len());
                self.message(Level::Info, said);
                Some(rows.len())
            }
            Err(e) => {
                let said = format!("Could not write {}: {e}", path.display());
                self.refuse(Level::Error, said);
                None
            }
        }
    }

    /// Takes the translations out of a filled in list, as one undo step.
    pub(super) fn read_translator_list(&mut self, path: &Path) -> Result<ListRead, String> {
        let unread = |e: String| format!("Could not read {}: {e}", path.display());
        let bytes = std::fs::read(path).map_err(|e| unread(e.to_string()))?;
        let csv = (path.extension()).is_some_and(|e| e.eq_ignore_ascii_case("csv"));
        let list = if csv {
            novo_workflow::generate::csv_rows(&decode_csv(&bytes))
        } else {
            read_grid(&bytes).map_err(|e| unread(e.to_string()))?
        };
        let project = (self.backend.document())
            .map(|d| d.project().clone())
            .ok_or("No project is open")?;
        let code = self
            .drawing_language_code()
            .ok_or("Pick the language of the list first")?;
        let mut table = ProjectTable::of_project(&project);
        let now = texts(&project, &table, &code);
        let read = take_list(&list, &now, &code, &mut table);
        if read.taken > 0 {
            self.set_translation_table("Read translations", &table);
        }
        let mut said = match read.taken {
            0 => "The list has no new translations".to_owned(),
            1 => "Read 1 translation".to_owned(),
            n => format!("Read {n} translations"),
        };
        if read.gone > 0 {
            said += &format!("; {} for texts no drawing has", read.gone);
        }
        self.message(Level::Info, said);
        if read.refused.is_empty() {
            Ok(read)
        } else {
            Err(read.refused.join("\n"))
        }
    }
}
