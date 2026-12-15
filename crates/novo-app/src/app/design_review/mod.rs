//! The Design review window (Learn window footer, or Ctrl K; command `help.design_review`), the in-app side
//! of the planted-defect projects (`novo_examples::defects`, course KOP-401).
//!
//! "Open flawed project" builds a clean example, plants its defects and opens the result as an
//! untitled project. The reviewer files findings (the device or cable, optionally a kind, a few
//! words), and "Grade" scores them: found, missed, false. "Show what I missed" names the missed
//! defects; it spoils the exercise, so it is off until asked. The same findings text works with
//! `kopercad-cli example defects <id> --grade`.

use eframe::egui;
use novo_core::{Document, Result as ModelResult};
use novo_examples::defects::{self, DefectKind, Findings, Grade, Reported};

use super::{Level, NovoApp};

#[cfg(test)]
mod tests;

/// What the window remembers between frames.
#[derive(Debug, Default)]
pub(in crate::app) struct ReviewWindow {
    /// Which defect project the picker shows (an index into [`defects::IDS`]).
    pick: usize,
    /// The defect project that was opened last: findings are graded against it.
    reviewing: Option<&'static str>,
    rows: Vec<Reported>,
    subject: String,
    /// 0 is "any kind", then [`DefectKind::ALL`].
    kind: usize,
    text: String,
    grade: Option<Grade>,
    reveal: bool,
}

impl ReviewWindow {
    fn add(&mut self) {
        let subject = self.subject.trim().to_owned();
        if subject.is_empty() {
            return;
        }
        self.rows.push(Reported {
            subject,
            kind: self
                .kind
                .checked_sub(1)
                .map(|i| DefectKind::ALL[i].word().to_owned()),
            text: self.text.trim().to_owned(),
        });
        self.subject.clear();
        self.text.clear();
        self.grade = None;
    }

    /// The findings as the `[[finding]]` file `kopercad-cli example defects --grade` reads.
    fn as_file(&self) -> String {
        let mut out = String::new();
        for r in &self.rows {
            out.push_str("[[finding]]\n");
            out.push_str(&format!("subject = {}\n", toml_string(&r.subject)));
            if let Some(kind) = &r.kind {
                out.push_str(&format!("kind = {}\n", toml_string(kind)));
            }
            if !r.text.is_empty() {
                out.push_str(&format!("text = {}\n", toml_string(&r.text)));
            }
            out.push('\n');
        }
        out
    }

    fn findings(&self) -> Findings {
        Findings {
            findings: self.rows.clone(),
        }
    }
}

fn toml_string(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// What the user chose in a frame.
enum Do {
    Open,
    UseSelection,
    Add,
    Remove(usize),
    Grade,
    Copy,
}

fn kind_label(kind: usize) -> &'static str {
    kind.checked_sub(1)
        .map_or("Any kind", |i| DefectKind::ALL[i].word())
}

fn example_label(id: &str) -> String {
    novo_examples::registry()
        .iter()
        .find(|s| s.id == id)
        .map_or_else(|| id.to_owned(), |s| s.name.to_owned())
}

/// The window's body. Pure drawing: it records what was pressed in `todo`.
fn draw(
    ui: &mut egui::Ui,
    w: &mut ReviewWindow,
    todo: &mut Vec<Do>,
    anchors: &mut Vec<(&'static str, egui::Response)>,
) {
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt("design_review_pick")
            .width(170.0)
            .selected_text(example_label(defects::IDS[w.pick]))
            .show_ui(ui, |ui| {
                for (i, id) in defects::IDS.iter().enumerate() {
                    ui.selectable_value(&mut w.pick, i, example_label(id));
                }
            });
        let open = ui.button("Open flawed project");
        if open.clicked() {
            todo.push(Do::Open);
        }
        anchors.push(("review.open", open));
    });
    if let Some(id) = w.reviewing
        && let Some(list) = defects::embedded(id)
    {
        let kinds: Vec<String> = list
            .count_by_kind()
            .iter()
            .map(|(k, n)| format!("{} {n}", k.word()))
            .collect();
        ui.label(format!(
            "{} planted defects: {}",
            list.defects.len(),
            kinds.join(", ")
        ));
    }
    draw_score(ui, w);
    ui.add_space(4.0);
    let subject = ui.add(
        egui::TextEdit::singleline(&mut w.subject)
            .hint_text("Device or cable, -K1")
            .desired_width(f32::INFINITY),
    );
    anchors.push(("review.subject", subject));
    ui.horizontal_wrapped(|ui| {
        let use_selection = ui.button("Use selection");
        if use_selection.clicked() {
            todo.push(Do::UseSelection);
        }
        anchors.push(("review.use_selection", use_selection));
        egui::ComboBox::from_id_salt("design_review_kind")
            .selected_text(kind_label(w.kind))
            .show_ui(ui, |ui| {
                for k in 0..=DefectKind::ALL.len() {
                    ui.selectable_value(&mut w.kind, k, kind_label(k));
                }
            });
    });
    let r = ui.add(
        egui::TextEdit::singleline(&mut w.text)
            .hint_text("What is wrong")
            .desired_width(f32::INFINITY),
    );
    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let ready = !w.subject.trim().is_empty();
    ui.horizontal_wrapped(|ui| {
        let add = ui.add_enabled(ready, egui::Button::new("Add finding"));
        if add.clicked() || (enter && ready) {
            todo.push(Do::Add);
        }
        anchors.push(("review.add", add));
        let grade = ui.add_enabled(w.reviewing.is_some(), egui::Button::new("Grade"));
        if grade.clicked() {
            todo.push(Do::Grade);
        }
        anchors.push(("review.grade", grade));
        let copy = ui.add_enabled(!w.rows.is_empty(), egui::Button::new("Copy findings"));
        if copy.clicked() {
            todo.push(Do::Copy);
        }
        anchors.push(("review.copy", copy));
        ui.checkbox(&mut w.reveal, "Show what I missed");
    });
    ui.separator();
    ui.label(egui::RichText::new("Findings").strong());
    if w.rows.is_empty() {
        ui.weak("None yet");
    }
    for (i, r) in w.rows.iter().enumerate() {
        ui.horizontal(|ui| {
            if ui.small_button(novo_theme::icons::X).clicked() {
                todo.push(Do::Remove(i));
            }
            let kind = r.kind.as_deref().unwrap_or("any kind");
            let said = if r.text.is_empty() {
                format!("{}  ·  {kind}", r.subject)
            } else {
                format!("{}  ·  {kind}  ·  {}", r.subject, r.text)
            };
            ui.add(egui::Label::new(said).wrap());
        });
    }
    draw_result(ui, w);
}

/// The score line of the last grading, drawn above the form so it is on screen when the pane is short.
fn draw_score(ui: &mut egui::Ui, w: &ReviewWindow) {
    let Some(g) = &w.grade else {
        return;
    };
    ui.add(
        egui::Label::new(
            egui::RichText::new(format!(
                "Found {} of {}  ·  missed {}  ·  false {}  ·  score {}",
                g.found.len(),
                g.found.len() + g.missed.len(),
                g.missed.len(),
                g.false_findings.len(),
                g.score()
            ))
            .strong(),
        )
        .wrap(),
    );
}

/// What the last grading says about each finding and each missed defect.
fn draw_result(ui: &mut egui::Ui, w: &ReviewWindow) {
    let (Some(g), Some(id)) = (&w.grade, w.reviewing) else {
        return;
    };
    for i in &g.false_findings {
        ui.label(format!(
            "Finding {i} names nothing that was planted, or repeats one"
        ));
    }
    // Which defects were missed spoils the exercise (their numbers and kinds), so it waits for the tick.
    if w.reveal {
        let list = defects::embedded(id);
        for (mid, kind) in &g.missed {
            let said = list
                .as_ref()
                .and_then(|l| l.defects.iter().find(|d| &d.id == mid))
                .map_or(String::new(), |d| format!(": {}", d.finding));
            ui.add(egui::Label::new(format!("Missed {mid} ({}){said}", kind.word())).wrap());
        }
    }
    if g.clean_sweep() {
        ui.label("Every planted defect found and nothing false");
    }
}

impl NovoApp {
    /// The Learn window's Design review button, or Ctrl K "Design review".
    pub(in crate::app) fn toggle_design_review(&mut self) {
        let eng = &mut self.wb.engineering;
        if eng.design_review.take().is_none() {
            eng.design_review = Some(ReviewWindow::default());
        }
    }

    pub(in crate::app) fn design_review_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.design_review.take() else {
            return;
        };
        let mut open = true;
        let mut todo = Vec::new();
        let mut anchors = Vec::new();
        super::panel::dialog(ctx, "Design review", [560.0, 520.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                super::window_help::add(
                    ctx,
                    "Open a flawed project, find what is wrong, file each finding with the device or cable and, if you like, its kind, then Grade. The score is the share found less 10 per false finding. Nothing here changes the project.",
                );
                egui::ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .show(ui, |ui| draw(ui, &mut win, &mut todo, &mut anchors));
            });
        for (id, response) in &anchors {
            let label = crate::app::learn::labels::anchor_label(id).unwrap_or(id);
            self.anchor_response(id, response, label);
        }
        for action in todo {
            match action {
                Do::Open => self.open_flawed_project(&mut win),
                Do::UseSelection => {
                    if let Some(tag) = self.selected_review_subject() {
                        win.subject = tag;
                    }
                }
                Do::Add => {
                    win.add();
                    if let Some(id) = win.reviewing {
                        self.wb.engineering.review_scores.remove(id);
                    }
                }
                Do::Remove(i) => {
                    if i < win.rows.len() {
                        win.rows.remove(i);
                        win.grade = None;
                        if let Some(id) = win.reviewing {
                            self.wb.engineering.review_scores.remove(id);
                        }
                    }
                }
                Do::Grade => {
                    if let Some(list) = win.reviewing.and_then(defects::embedded) {
                        let grade = defects::grade(&list, &win.findings());
                        if let Some(id) = win.reviewing {
                            self.wb
                                .engineering
                                .review_scores
                                .insert(id.to_owned(), grade.score());
                        }
                        win.grade = Some(grade);
                    }
                }
                Do::Copy => {
                    ctx.copy_text(win.as_file());
                    self.message(Level::Info, "Findings copied as text");
                }
            }
        }
        if open {
            self.wb.engineering.design_review = Some(win);
        }
    }

    /// The tag of the selected device, as the text a finding names it by.
    fn selected_review_subject(&self) -> Option<String> {
        let symbol = self.selected_symbol()?;
        let project = self.backend.document()?.project();
        let device = project.symbol(symbol)?.device()?;
        Some(project.device(device)?.tag.to_string())
    }

    /// Builds the clean example, plants its defects and opens the result as an untitled project.
    fn open_flawed_project(&mut self, win: &mut ReviewWindow) {
        let id = defects::IDS[win.pick];
        let (Some(list), Some(spec)) = (
            defects::embedded(id),
            novo_examples::registry().into_iter().find(|s| s.id == id),
        ) else {
            self.message(Level::Error, "That review project is not available");
            return;
        };
        let failed = std::cell::RefCell::new(None::<String>);
        let name = format!("{} (design review)", spec.name);
        // A lesson that asked for the review goes on over the flawed project.
        self.learn_keep_through_open(true);
        self.open_built(
            &name,
            |doc: &mut Document| -> ModelResult<novo_core::ChangeSet> {
                let built = (spec.build)(doc).and_then(|()| defects::plant(doc, &list).map_err(|e| e.to_string()));
                *failed.borrow_mut() = built.err();
                Ok(novo_core::ChangeSet::default())
            },
            "Design review: find what is wrong, then file your findings in the Design review window.",
            true,
        );
        self.learn_keep_through_open(false);
        if let Some(e) = failed.into_inner() {
            self.message(
                Level::Error,
                format!("Could not build the review project: {e}"),
            );
            return;
        }
        // The findings are cleared, so a score filed for them goes too (a lesson step must not tick
        // on a review nobody has filed). That covers the project left behind as well as this one.
        if let Some(old) = win.reviewing {
            self.wb.engineering.review_scores.remove(old);
        }
        self.wb.engineering.review_scores.remove(id);
        win.reviewing = Some(id);
        win.rows.clear();
        win.grade = None;
    }
}
