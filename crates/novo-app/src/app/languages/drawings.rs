//! The "Drawings" half of the Languages window: the second language of what is typed in the
//! drawings, in place of the typed text or under it. The translations go into the project's
//! table, the one the reports use.

use std::collections::BTreeMap;

use eframe::egui;
use novo_canvas::model::{DRAWING_BOTH_KEY, DRAWING_LANGUAGE_KEY, DrawingLanguage, drawing_texts};
use novo_checks::standards::set_info_property;
use novo_core::{Project, Value};
use novo_reports::i18n::{LanguageInfo, ProjectTable};
use novo_theme::widgets;

use crate::app::NovoApp;

/// What the person did in the section.
pub(super) enum Ask {
    /// Show the drawings in this language; `None` as typed.
    Show(Option<String>),
    Both(bool),
    /// The translation of a typed text into the shown language; empty removes it.
    Translate(String, String),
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
            Ask::Show(code) => self.set_drawing_language(code.as_deref()),
            Ask::Both(on) => {
                self.edit_project("Language of the drawings", |tx| {
                    set_info_property(tx, DRAWING_BOTH_KEY, on.then_some(Value::Bool(true)))
                });
            }
            Ask::Translate(typed, text) => {
                let code = self
                    .backend
                    .document()
                    .and_then(|d| DrawingLanguage::of_project(d.project()))?
                    .code;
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
}
