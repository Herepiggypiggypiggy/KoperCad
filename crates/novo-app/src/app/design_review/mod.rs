//! The Design review window (Learn window footer, or Ctrl K; command `help.design_review`), the in-app side
//! of the planted-defect projects (`novo_examples::defects`, course KOP-401).
//!
//! "Open flawed project" builds a clean example, plants its defects and opens the result as an
//! untitled project. The reviewer files findings (the device or cable, optionally a kind, a few
//! words), and "Grade" scores them: found, missed, false. "Show what I missed" names the missed
//! defects; it spoils the exercise, so it is off until asked. The same findings text works with
//! `kopercad-cli example defects <id> --grade`.

use eframe::egui;
use novo_core::{AnyId, Document, Result as ModelResult, SymbolRole};
use novo_examples::defects::{self, DefectKind, Findings, Grade, Reported};

use super::workspace::Workspace;
use super::{Level, NovoApp};

/// How a review project builds its clean example into a document.
type Builder = Box<dyn Fn(&mut Document) -> Result<(), String> + Send>;

#[cfg(test)]
mod tests;

/// What the window remembers between frames.
#[derive(Debug, Default)]
pub(in crate::app) struct ReviewWindow {
    /// Which defect project the picker shows (an index into the [`Entry`] list: the program's own,
    /// then the installed add-ons').
    pick: usize,
    /// The defect project that was opened last: findings are graded against it.
    reviewing: Option<String>,
    rows: Vec<Reported>,
    subject: String,
    /// 0 is "any kind", then [`DefectKind::ALL`].
    kind: usize,
    text: String,
    grade: Option<Grade>,
    reveal: bool,
    /// Open flawed project was pressed with findings filed: asked before they are dropped.
    drop_asked: bool,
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

/// One defect project the picker offers.
#[derive(Debug, Clone)]
struct Entry {
    id: String,
    label: String,
    /// The add-on that carries it; none for the program's own.
    addon: Option<String>,
}

fn example_label(id: &str) -> String {
    novo_examples::registry()
        .iter()
        .find(|s| s.id == id)
        .map_or_else(|| id.to_owned(), |s| s.name.to_owned())
}

/// The program's own defect projects, then those of examples that add-ons carry (a `defects.toml`
/// beside their `example.toml`).
fn entries(app: &NovoApp) -> Vec<Entry> {
    let mut out: Vec<Entry> = defects::IDS
        .iter()
        .map(|id| Entry {
            id: (*id).to_owned(),
            label: example_label(id),
            addon: None,
        })
        .collect();
    out.extend(
        app.wb
            .addons
            .examples
            .iter()
            .filter(|e| e.defects.is_some())
            .map(|e| Entry {
                id: e.id.clone(),
                label: e.name.clone(),
                addon: Some(e.addon.clone()),
            }),
    );
    out
}

/// The planted defects of a defect project by example id.
fn defects_of(app: &NovoApp, id: &str) -> Option<defects::Defects> {
    defects::embedded(id).or_else(|| {
        app.wb
            .addons
            .examples
            .iter()
            .find(|e| e.id == id)
            .and_then(|e| e.defects.clone())
    })
}

/// The window's body. Pure drawing: it records what was pressed in `todo`.
fn draw(
    ui: &mut egui::Ui,
    w: &mut ReviewWindow,
    todo: &mut Vec<Do>,
    anchors: &mut Vec<(&'static str, egui::Response)>,
    entries: &[Entry],
    lookup: &dyn Fn(&str) -> Option<defects::Defects>,
) {
    w.pick = w.pick.min(entries.len().saturating_sub(1));
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt("design_review_pick")
            .width(170.0)
            .selected_text(entries.get(w.pick).map_or("", |e| e.label.as_str()))
            .show_ui(ui, |ui| {
                for (i, e) in entries.iter().enumerate() {
                    ui.selectable_value(&mut w.pick, i, e.label.as_str());
                }
            });
        let open = ui.button("Open flawed project");
        if open.clicked() {
            if w.rows.is_empty() {
                todo.push(Do::Open);
            } else {
                w.drop_asked = true;
            }
        }
        anchors.push(("review.open", open));
    });
    // With no finding left there is nothing to ask about, then or later.
    w.drop_asked &= !w.rows.is_empty();
    if w.drop_asked {
        ui.label(format!(
            "Opening a flawed project drops your {} filed finding{}.",
            w.rows.len(),
            if w.rows.len() == 1 { "" } else { "s" }
        ));
        ui.horizontal_wrapped(|ui| {
            if ui.button("Drop them and open").clicked() {
                w.drop_asked = false;
                todo.push(Do::Open);
            }
            if ui.button("Keep them").clicked() {
                w.drop_asked = false;
            }
        });
    }
    if let Some(id) = w.reviewing.as_deref()
        && let Some(list) = lookup(id)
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
    draw_result(ui, w, lookup);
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
fn draw_result(
    ui: &mut egui::Ui,
    w: &ReviewWindow,
    lookup: &dyn Fn(&str) -> Option<defects::Defects>,
) {
    let (Some(g), Some(id)) = (&w.grade, w.reviewing.as_deref()) else {
        return;
    };
    for i in &g.false_findings {
        ui.label(format!(
            "Finding {i} names nothing that was planted, or repeats one"
        ));
    }
    // Which defects were missed spoils the exercise (their numbers and kinds), so it waits for the tick.
    if w.reveal {
        let list = lookup(id);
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
        let entries = entries(self);
        let known: std::collections::BTreeMap<String, defects::Defects> = entries
            .iter()
            .filter_map(|e| Some((e.id.clone(), defects_of(self, &e.id)?)))
            .collect();
        super::panel::dialog(ctx, "Design review", [560.0, 520.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                super::window_help::add(
                    ctx,
                    "Open a flawed project, find what is wrong, file each finding with the device or cable and, if you like, its kind, then Grade. The score is the share found less 10 per false finding. Nothing here changes the project.",
                );
                egui::ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        draw(ui, &mut win, &mut todo, &mut anchors, &entries, &|id| {
                            known.get(id).cloned()
                        })
                    });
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
                    if let Some(id) = &win.reviewing {
                        self.wb.engineering.review_scores.remove(id);
                    }
                }
                Do::Remove(i) => {
                    if i < win.rows.len() {
                        win.rows.remove(i);
                        win.grade = None;
                        if let Some(id) = &win.reviewing {
                            self.wb.engineering.review_scores.remove(id);
                        }
                    }
                }
                Do::Grade => {
                    if let Some(list) = win.reviewing.as_deref().and_then(|id| defects_of(self, id))
                    {
                        let grade = defects::grade(&list, &win.findings());
                        if let Some(id) = &win.reviewing {
                            self.wb
                                .engineering
                                .review_scores
                                .insert(id.clone(), grade.score());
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

    /// The tag of the selected device or cable, as the text a finding names it by. A cable is
    /// picked on the drawing by one of its cores (walk KOP-401: the defect is cable W1).
    fn selected_review_subject(&self) -> Option<String> {
        let project = self.backend.document()?.project();
        // On the cabinet the choice is the device picked there, never a leftover on a page.
        if self.workspace() == Workspace::Cabinet {
            let [id] = self.cabinet_selected()[..] else {
                return None;
            };
            let device = project.devices().find(|d| d.id.raw() == id)?;
            return Some(device.tag.to_string());
        }
        // In Reports the row clicked last is what the person sees selected; the
        // drawing's selection follows only when the drawing is shown (B7-715).
        if self.workspace() == Workspace::Reports && self.reports_view.picked.is_some() {
            return match self.reports_view.picked {
                Some(AnyId::Cable(c)) => Some(project.cable(c)?.tag.to_string()),
                _ => self.reports_picked(),
            };
        }
        match self.selection_or_picked_wire().as_slice() {
            [AnyId::Symbol(s)] => {
                let symbol = project.symbol(*s)?;
                // A terminal is named by its strip.
                let device = match &symbol.role {
                    SymbolRole::Terminal { terminals } => {
                        project.terminal(*terminals.first()?)?.strip
                    }
                    _ => symbol.device()?,
                };
                Some(project.device(device)?.tag.to_string())
            }
            [AnyId::Wire(w)] => {
                let cable = project.cable_of_wire(*w)?;
                Some(project.cable(cable)?.tag.to_string())
            }
            [AnyId::Cable(c)] => Some(project.cable(*c)?.tag.to_string()),
            _ => None,
        }
    }

    /// Builds the clean example, plants its defects and opens the result as an untitled project.
    fn open_flawed_project(&mut self, win: &mut ReviewWindow) {
        let list_entries = entries(self);
        let Some(entry) = list_entries.get(win.pick).cloned() else {
            self.message(Level::Error, "That review project is not available");
            return;
        };
        let id = entry.id.as_str();
        let built_by: Option<(String, Builder)> = match &entry.addon {
            None => novo_examples::registry()
                .into_iter()
                .find(|s| s.id == id)
                .map(|s| {
                    let name = s.name.to_owned();
                    let build: Builder = Box::new(move |doc| (s.build)(doc));
                    (name, build)
                }),
            Some(_) => self
                .wb
                .addons
                .examples
                .iter()
                .find(|e| e.id == id)
                .map(|e| {
                    let spec = e.spec.clone();
                    let build: Builder = Box::new(move |doc| {
                        novo_examples::build::build_spec(doc, &spec)
                            .map(|_| ())
                            .map_err(|e| e.to_string())
                    });
                    (e.name.clone(), build)
                }),
        };
        let (Some(list), Some((spec_name, build))) = (defects_of(self, id), built_by) else {
            self.message(Level::Error, "That review project is not available");
            return;
        };
        let name = format!("{spec_name} (design review)");
        // A lesson that asked for the review goes on over the flawed project.
        self.learn_keep_through_open(true);
        let opening = self.open_built_then(
            &name,
            move |doc: &mut Document| -> ModelResult<novo_core::ChangeSet> {
                build(doc)
                    .and_then(|()| defects::plant(doc, &list).map_err(|e| e.to_string()))
                    .map_err(|reason| novo_core::ModelError::Refused {
                        what: "Design review project".into(),
                        reason,
                    })?;
                Ok(novo_core::ChangeSet::default())
            },
            "Design review: find what is wrong, then file your findings in the Design review window.",
            true,
            |_| {},
        );
        self.keep_lesson_through_build();
        self.learn_keep_through_open(false);
        if !opening {
            return;
        }
        // The findings are cleared, so a score filed for them goes too (a lesson step must not tick
        // on a review nobody has filed). That covers the project left behind as well as this one.
        if let Some(old) = &win.reviewing {
            self.wb.engineering.review_scores.remove(old);
        }
        self.wb.engineering.review_scores.remove(id);
        win.reviewing = Some(id.to_owned());
        win.rows.clear();
        win.grade = None;
    }
}
