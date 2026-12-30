//! The progress page: completed lessons per level and per topic, and the
//! skills of the completed lessons. Read from the progress file only.

use std::collections::BTreeMap;

use eframe::egui;
use novo_learn::Standing;
use novo_theme::metals::Metal;

use super::Section;
use super::certificate::Certificate;
use crate::app::NovoApp;

/// The skills shown: the most practised ones.
const SKILLS: usize = 40;

impl NovoApp {
    pub(super) fn space_progress(&mut self, ui: &mut egui::Ui, m: &Metal) {
        let lang = self.learn.lang;
        let drafts = self.learn.show_drafts;
        let width = ui.available_width().min(760.0);
        let mut open: Option<String> = None;
        let mut wanted: Option<Certificate> = None;
        let mut name = self.learn.progress().certificate_name.clone();
        let before = name.clone();
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.set_max_width(width);
                let catalog = &self.learn.catalog;
                let progress = self.learn.progress();
                let tracks: Vec<_> = catalog
                    .tracks
                    .iter()
                    .map(|t| (t, catalog.track_summary(progress, &t.id, drafts)))
                    .filter(|(_, s)| s.total > 0)
                    .collect();
                let done: usize = tracks.iter().map(|(_, s)| s.done).sum();
                let total: usize = tracks.iter().map(|(_, s)| s.total).sum();
                let heading = |ui: &mut egui::Ui, key: &str| {
                    ui.add_space(14.0);
                    ui.label(
                        egui::RichText::new(self.learn.say(key))
                            .strong()
                            .color(m.accent_light),
                    );
                };
                let bar = |ui: &mut egui::Ui, done: usize, total: usize| {
                    ui.add(
                        egui::ProgressBar::new(done as f32 / total.max(1) as f32)
                            .desired_width(width * 0.4)
                            .desired_height(8.0)
                            .fill(m.accent),
                    );
                };
                ui.heading(
                    egui::RichText::new(self.learn.say("progress_title")).color(m.accent_light),
                );
                ui.label(
                    egui::RichText::new(self.learn.say_with(
                        "progress_totals",
                        &[("done", &done.to_string()), ("total", &total.to_string())],
                    ))
                    .color(m.text),
                );

                heading(ui, "progress_levels");
                // Each lesson counts in one row, so the rows add up to the total above.
                let mut rest: BTreeMap<&str, bool> = catalog
                    .visible(drafts)
                    .map(|e| {
                        let done = progress.standing(&e.lesson) == Standing::Completed;
                        (e.lesson.id.as_str(), done)
                    })
                    .collect();
                let row = |ui: &mut egui::Ui, title: &str, lessons: &[bool], date: Option<&str>| {
                    let done = lessons.iter().filter(|d| **d).count();
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(title).color(m.text));
                        bar(ui, done, lessons.len());
                        ui.weak(format!("{done}/{}", lessons.len()));
                        if let Some(date) = date {
                            ui.weak(
                                self.learn
                                    .say_with("progress_level_done", &[("date", date)]),
                            );
                        }
                    });
                };
                for programme in &catalog.programmes {
                    let courses = programme
                        .courses
                        .iter()
                        .filter_map(|c| c.path.as_deref())
                        .filter_map(|id| catalog.paths.iter().find(|p| p.id == id))
                        .flat_map(|p| p.lessons.iter());
                    let lessons: Vec<bool> = courses
                        .chain(programme.capstone.iter())
                        .chain(programme.selfcheck.iter())
                        .filter_map(|id| rest.remove(id.as_str()))
                        .collect();
                    let date = progress.programmes.get(&programme.id);
                    row(
                        ui,
                        programme.title(lang),
                        &lessons,
                        date.map(String::as_str),
                    );
                }
                if !rest.is_empty() {
                    let lessons: Vec<bool> = rest.into_values().collect();
                    row(
                        ui,
                        &self.learn.say("progress_outside_levels"),
                        &lessons,
                        None,
                    );
                }

                heading(ui, "progress_certificates");
                let titles = |path: &str| -> Vec<String> {
                    catalog
                        .paths
                        .iter()
                        .find(|p| p.id == path)
                        .map(|p| {
                            catalog
                                .path_lessons(p, drafts)
                                .map(|e| e.lesson.title(lang).to_owned())
                                .collect()
                        })
                        .unwrap_or_default()
                };
                // Courses and levels with every lesson completed.
                let mut earned: Vec<Certificate> = Vec::new();
                for programme in &catalog.programmes {
                    for course in &programme.courses {
                        let sum = catalog.course_summary(progress, course, drafts);
                        if sum.total > 0 && sum.done == sum.total {
                            earned.push(Certificate {
                                title: format!("{} {}", course.code, course.title(lang)),
                                lessons: titles(course.path.as_deref().unwrap_or_default()),
                            });
                        }
                    }
                    if progress.programmes.contains_key(&programme.id) {
                        earned.push(Certificate {
                            title: programme.title(lang).to_owned(),
                            lessons: programme
                                .courses
                                .iter()
                                .flat_map(|c| titles(c.path.as_deref().unwrap_or_default()))
                                .collect(),
                        });
                    }
                }
                if earned.is_empty() {
                    ui.weak(self.learn.say("certificate_none"));
                } else {
                    ui.horizontal(|ui| {
                        ui.label(self.learn.say("certificate_name"));
                        ui.add(
                            egui::TextEdit::singleline(&mut name)
                                .char_limit(80)
                                .desired_width(width * 0.4),
                        );
                    });
                    for certificate in earned {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(&certificate.title).color(m.text));
                            if ui.button(self.learn.say("certificate_button")).clicked() {
                                wanted = Some(certificate);
                            }
                        });
                    }
                    if let Some(line) = &self.learn.certificate_line {
                        ui.weak(line);
                    }
                }

                heading(ui, "progress_topics");
                for (track, s) in &tracks {
                    ui.horizontal(|ui| {
                        if ui.link(track.title(lang)).clicked() {
                            open = Some(track.id.clone());
                        }
                        bar(ui, s.done, s.total);
                        ui.weak(format!("{}/{}", s.done, s.total));
                    });
                }

                heading(ui, "progress_skills");
                let skills = catalog.practised_topics(progress, drafts);
                if skills.is_empty() {
                    ui.weak(self.learn.say("progress_no_skills"));
                }
                ui.horizontal_wrapped(|ui| {
                    for (name, n) in skills.iter().take(SKILLS) {
                        let chip = match n {
                            1 => name.clone(),
                            n => format!("{name} \u{d7}{n}"),
                        };
                        egui::Frame::new()
                            .stroke(egui::Stroke::new(1.0, m.edge))
                            .corner_radius(8)
                            .inner_margin(egui::Margin::symmetric(8, 2))
                            .show(ui, |ui| ui.label(egui::RichText::new(chip).color(m.text)));
                    }
                });

                if !progress.notes.is_empty() {
                    heading(ui, "progress_notes");
                    for (id, notes) in &progress.notes {
                        let Some(entry) = catalog.get(id) else {
                            continue;
                        };
                        ui.label(
                            egui::RichText::new(entry.lesson.title(lang))
                                .strong()
                                .color(m.text),
                        );
                        // In the order of the lesson; a note on a step that has gone stays in the file.
                        for step in &entry.lesson.steps {
                            if let Some(note) = notes.get(&step.id) {
                                ui.weak(step.title(lang));
                                ui.label(egui::RichText::new(note).color(m.text));
                            }
                        }
                    }
                }
                if let Some(next) = progress.missed.iter().map(|q| q.due.as_str()).min() {
                    ui.add_space(14.0);
                    ui.weak(self.learn.say_with(
                        "progress_waiting",
                        &[("n", &progress.missed.len().to_string()), ("date", next)],
                    ));
                }
            });
        });
        if name != before {
            self.learn.set_certificate_name(&name);
        }
        if let Some(certificate) = wanted {
            self.write_certificate(&certificate);
        }
        if let Some(id) = open {
            self.go(Section::Topic(id));
        }
    }
}
