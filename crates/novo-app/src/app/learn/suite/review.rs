//! The review page: questions answered wrong in a lesson come back after a few days, one at a
//! time, without opening the lesson's drawing.

use eframe::egui;
use novo_theme::metals::Metal;

use crate::app::NovoApp;
use crate::app::learn::{date_in, today};

/// One due question, copied out so drawing needs no borrow.
struct Question {
    lesson: String,
    step: String,
    lesson_title: String,
    step_title: String,
    text: String,
    options: Vec<String>,
    answer: usize,
    why: String,
}

impl NovoApp {
    /// The due questions whose lesson and step still exist, longest waiting first.
    fn due_questions(&self) -> Vec<Question> {
        let lang = self.learn.lang;
        self.learn
            .progress()
            .due(&today())
            .into_iter()
            .filter_map(|m| self.question(&m.lesson, &m.step, lang))
            .collect()
    }

    fn question(&self, lesson: &str, step: &str, lang: novo_learn::Lang) -> Option<Question> {
        let entry = self.learn.catalog.get(lesson)?;
        let s = entry.lesson.steps.iter().find(|s| s.id == step)?;
        let p = s.predict.as_ref()?;
        Some(Question {
            lesson: lesson.to_owned(),
            step: step.to_owned(),
            lesson_title: entry.lesson.title(lang).to_owned(),
            step_title: s.title(lang).to_owned(),
            text: s.text(lang).to_owned(),
            options: p.options(lang).to_vec(),
            answer: p.answer,
            why: p.why(lang).to_owned(),
        })
    }

    /// The home page's line into the review, when something is due.
    pub(super) fn review_offer(&mut self, ui: &mut egui::Ui) {
        let due = self.due_questions().len();
        if due == 0 {
            return;
        }
        let key = if due == 1 {
            "review_due_one"
        } else {
            "review_due"
        };
        let label = self.learn.say_with(key, &[("n", &due.to_string())]);
        if ui.button(label).clicked() {
            self.learn.review_open = true;
            self.learn.review_answer = None;
        }
    }

    pub(super) fn space_review(&mut self, ui: &mut egui::Ui, m: &Metal) {
        let lang = self.learn.lang;
        let answered = self.learn.review_answer.clone();
        let question = match &answered {
            Some((lesson, step, _)) => self.question(lesson, step, lang),
            None => self.due_questions().into_iter().next(),
        };
        let width = ui.available_width().min(760.0);
        // A long question and its explanation must not push "Next question" off the screen.
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.set_max_width(width);
                ui.heading(
                    egui::RichText::new(self.learn.say("review_title")).color(m.accent_light),
                );
                let Some(q) = question else {
                    ui.add_space(12.0);
                    ui.label(egui::RichText::new(self.learn.say("review_done")).color(m.text));
                    return;
                };
                let left = self.due_questions().len();
                let left = self
                    .learn
                    .say_with("review_left", &[("n", &left.to_string())]);
                ui.label(
                    egui::RichText::new(format!("{}  ·  {left}", q.lesson_title))
                        .small()
                        .color(m.text),
                );
                ui.add_space(10.0);
                ui.label(egui::RichText::new(&q.step_title).strong().color(m.text));
                self.markup(ui, &q.text);
                // Many questions look at the lesson's drawing, which this page does not have.
                if ui.link(self.learn.say("review_open_lesson")).clicked() {
                    self.start_lesson(&q.lesson);
                }
                ui.add_space(8.0);
                let chosen = answered.as_ref().map(|a| a.2);
                for (i, option) in q.options.iter().enumerate() {
                    let mark = if chosen == Some(i) { "● " } else { "" };
                    let button = egui::Button::new(format!("{mark}{option}"));
                    if ui.add_enabled(chosen.is_none(), button).clicked() {
                        self.learn.review_answer = Some((q.lesson.clone(), q.step.clone(), i));
                        self.learn
                            .review(&q.lesson, &q.step, i == q.answer, date_in);
                    }
                }
                if let Some(chosen) = chosen {
                    ui.add_space(6.0);
                    let key = if chosen == q.answer {
                        "predict_right"
                    } else {
                        "predict_wrong"
                    };
                    ui.label(
                        egui::RichText::new(self.learn.say(key))
                            .strong()
                            .color(m.text),
                    );
                    self.markup(ui, &q.why);
                    ui.add_space(8.0);
                    if ui.button(self.learn.say("review_next")).clicked() {
                        self.learn.review_answer = None;
                    }
                }
            });
        });
    }
}
