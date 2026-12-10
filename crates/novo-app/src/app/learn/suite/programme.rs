//! The Programme page of the Learn window: the ladder Lead, Tin, Aluminium,
//! Koper, one programme's courses with progress, the capstone and the
//! self-checks with the gates each last met, the next step to take and the
//! completion badge. Words are in `assets/lessons/ui.toml`.

use eframe::egui;
use novo_learn::grade::gate_key;
use novo_learn::programme::{CourseStanding, Next, Programme};
use novo_theme::icons;

use super::{Start, progress_bar};
use crate::app::NovoApp;
use crate::theme::ui_palette;

impl NovoApp {
    pub(super) fn suite_programme(&mut self, ui: &mut egui::Ui, id: &str, start: &mut Start) {
        let Some(programme) = self.learn.catalog.programme(id).cloned() else {
            return;
        };
        let lang = self.learn.lang;
        let drafts = self.learn.show_drafts;
        let standing =
            self.learn
                .catalog
                .programme_standing(self.learn.progress(), &programme, drafts);
        self.eyebrow(ui, "eyebrow_programme");
        self.heading_row(ui, programme.title(lang), programme.who(lang));
        ui.add_space(6.0);
        self.ladder(ui);
        ui.add_space(8.0);
        if let Some(date) = self.learn.progress().programmes.get(&programme.id).cloned() {
            ui.horizontal(|ui| {
                ui.colored_label(ui_palette().success, icons::SEAL_CHECK);
                ui.strong(self.learn.say_with(
                    "programme_completed",
                    &[("programme", programme.title(lang)), ("date", &date)],
                ));
            });
        } else if let Some(req) = programme
            .requires
            .as_deref()
            .and_then(|r| self.learn.catalog.programme(r))
            .filter(|r| !self.learn.progress().programmes.contains_key(&r.id))
        {
            ui.small(
                self.learn
                    .say_with("programme_do_first", &[("programme", req.title(lang))]),
            );
        }
        for (key, text) in [
            ("programme_entry", programme.entry(lang)),
            ("programme_exit", programme.exit(lang)),
        ] {
            if !text.is_empty() {
                ui.add_space(2.0);
                ui.small(format!("{} {text}", self.learn.say(key)));
            }
        }
        ui.add_space(8.0);
        if let Some(next) = &standing.next {
            self.programme_next(ui, next, start);
            ui.add_space(8.0);
        }
        section_courses(self, ui, &programme, &standing.courses, start);
        self.programme_graded(ui, &programme, start);
    }

    /// The four rungs side by side: a tick on the ones earned.
    fn ladder(&mut self, ui: &mut egui::Ui) {
        let lang = self.learn.lang;
        let current = self.learn.programme.clone();
        let rungs: Vec<(String, String, String, bool)> = self
            .learn
            .catalog
            .programmes
            .iter()
            .map(|p| {
                (
                    p.id.clone(),
                    p.title(lang).to_owned(),
                    p.band.clone(),
                    self.learn.progress().programmes.contains_key(&p.id),
                )
            })
            .collect();
        ui.horizontal_wrapped(|ui| {
            for (n, (id, title, band, earned)) in rungs.iter().enumerate() {
                if n > 0 {
                    ui.label(icons::CARET_RIGHT);
                }
                let tick = if *earned {
                    format!("{} ", icons::CHECK)
                } else {
                    String::new()
                };
                let on = current.as_deref() == Some(id.as_str());
                if ui
                    .selectable_label(on, format!("{tick}{title} {band}"))
                    .clicked()
                {
                    self.learn.programme = Some(id.clone());
                }
            }
        });
    }

    fn programme_next(&mut self, ui: &mut egui::Ui, next: &Next, start: &mut Start) {
        let lang = self.learn.lang;
        let Some(entry) = self.learn.catalog.get(next.lesson_id()).cloned() else {
            return;
        };
        let running = self.learn.running() == Some(entry.lesson.id.as_str());
        ui.horizontal(|ui| {
            ui.label(self.learn.say("programme_next"));
            if ui
                .button(format!("{} {}", icons::PLAY, entry.lesson.title(lang)))
                .clicked()
            {
                *start = Some((entry.lesson.id.clone(), running));
            }
        });
    }

    /// The capstone and the self-checks, as lesson cards with the gates of
    /// the last grading under each.
    fn programme_graded(&mut self, ui: &mut egui::Ui, programme: &Programme, start: &mut Start) {
        let mut rows: Vec<(&'static str, String)> = Vec::new();
        if let Some(id) = &programme.capstone {
            rows.push(("programme_capstone", id.clone()));
        }
        rows.extend(
            programme
                .selfcheck
                .iter()
                .map(|id| ("programme_selfcheck", id.clone())),
        );
        for (label, id) in rows {
            let Some(entry) = self.learn.catalog.get(&id).cloned() else {
                continue;
            };
            ui.add_space(8.0);
            section_label(ui, &self.learn.say(label));
            if entry.lesson.status == novo_learn::lesson::Status::Draft && !self.learn.show_drafts {
                ui.small(self.learn.say("course_planned"));
                continue;
            }
            self.lesson_card(ui, &entry, None, start);
            self.gate_list(ui, &entry.lesson);
        }
    }

    /// "Gates met 2/3" and each gate with a tick or a cross, from the last
    /// grading (nothing before the first).
    fn gate_list(&self, ui: &mut egui::Ui, lesson: &novo_learn::Lesson) {
        let p = ui_palette();
        let record = self.learn.progress().grades.get(&lesson.id);
        let (met, total) = record.map_or((0, lesson.grade.len()), |r| r.score());
        ui.add_space(2.0);
        ui.small(self.learn.say_with(
            "gates_met",
            &[("met", &met.to_string()), ("total", &total.to_string())],
        ));
        ui.horizontal_wrapped(|ui| {
            for gate in &lesson.grade {
                let ok = record.is_some_and(|r| r.met.contains(gate));
                let (icon, colour) = if ok {
                    (icons::CHECK_CIRCLE, p.success)
                } else {
                    (icons::CIRCLE, p.text_tertiary)
                };
                ui.colored_label(colour, icon);
                ui.label(self.learn.say(&gate_key(gate)));
                ui.add_space(6.0);
            }
        });
    }
}

use novo_theme::widgets::section_label;

/// The courses, in order, each with its progress and a button to its next
/// lesson. A course not written yet is listed as planned.
fn section_courses(
    app: &mut NovoApp,
    ui: &mut egui::Ui,
    programme: &Programme,
    courses: &[CourseStanding],
    start: &mut Start,
) {
    let p = ui_palette();
    let lang = app.learn.lang;
    let drafts = app.learn.show_drafts;
    section_label(ui, &app.learn.say("programme_courses"));
    for (course, standing) in programme.courses.iter().zip(courses) {
        let next = course
            .path
            .as_deref()
            .and_then(|id| app.learn.catalog.paths.iter().find(|x| x.id == id))
            .and_then(|path| {
                app.learn
                    .catalog
                    .path_next(app.learn.progress(), path, drafts)
            })
            .map(|e| e.lesson.id.clone());
        egui::Frame::new()
            .fill(p.sunken)
            .stroke(egui::Stroke::new(1.0, p.border_subtle))
            .corner_radius(egui::CornerRadius::same(8))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(&standing.code)
                            .monospace()
                            .color(p.text_secondary),
                    );
                    ui.strong(course.title(lang));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if standing.complete() {
                            ui.colored_label(p.success, icons::CHECK_CIRCLE);
                        } else if let Some(id) = &next {
                            let label = if standing.done > 0 {
                                app.learn.say("continue")
                            } else {
                                app.learn.say("start")
                            };
                            if ui.button(format!("{} {label}", icons::PLAY)).clicked() {
                                let running = app.learn.running() == Some(id.as_str());
                                *start = Some((id.clone(), running));
                            }
                        }
                    });
                });
                if standing.planned {
                    ui.small(app.learn.say("course_planned"));
                } else {
                    let frac = standing.done as f32 / standing.total.max(1) as f32;
                    progress_bar(ui, frac);
                    ui.small(format!("{}/{}", standing.done, standing.total));
                }
            });
        ui.add_space(6.0);
    }
}
