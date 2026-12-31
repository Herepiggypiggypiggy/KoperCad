//! The progress page: completed lessons per level and per topic, and the
//! skills of the completed lessons. Read from the progress file only.

use eframe::egui;
use novo_learn::{Entry, Standing};
use novo_theme::metals::Metal;

use super::Section;
use super::certificate::Certificate;
use crate::app::NovoApp;
use crate::app::learn::today;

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
                    let fill = if done == 0 {
                        egui::Color32::TRANSPARENT
                    } else {
                        m.accent
                    };
                    ui.add(
                        egui::ProgressBar::new(done as f32 / total.max(1) as f32)
                            .desired_width(width * 0.4)
                            .desired_height(8.0)
                            .fill(fill),
                    );
                };
                // The titles share one width, so the bars start under each other.
                let named = |ui: &mut egui::Ui, add: &mut dyn FnMut(&mut egui::Ui)| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(width * 0.42, ui.spacing().interact_size.y),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_min_width(width * 0.42);
                            add(ui);
                        },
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
                let row = |ui: &mut egui::Ui, title: &str, lessons: &[bool], date: Option<&str>| {
                    let done = lessons.iter().filter(|d| **d).count();
                    ui.horizontal(|ui| {
                        named(ui, &mut |ui| {
                            ui.label(egui::RichText::new(title).color(m.text));
                        });
                        bar(ui, done, lessons.len());
                        ui.weak(format!("{done}/{}", lessons.len()));
                    });
                    // Under the bar, on its own line.
                    if let Some(date) = date {
                        ui.horizontal(|ui| {
                            named(ui, &mut |_| {});
                            ui.weak(
                                self.learn
                                    .say_with("progress_level_done", &[("date", date)]),
                            );
                        });
                    }
                };
                // Each lesson counts in one row, so the rows add up to the total above.
                for (programme, lessons) in catalog.level_rows(progress, drafts) {
                    match programme {
                        Some(p) => {
                            let date = progress.programmes.get(&p.id);
                            row(ui, p.title(lang), &lessons, date.map(String::as_str));
                        }
                        None => {
                            let title = self.learn.say("progress_outside_levels");
                            row(ui, &title, &lessons, None);
                        }
                    }
                }

                heading(ui, "progress_certificates");
                // A certificate says "completed all of them", so it counts what is shipped (no
                // drafts) and only lessons done without a skipped step or "Do it for me".
                let certificate = |title: String, lessons: Vec<&Entry>| {
                    let all = !lessons.is_empty()
                        && lessons
                            .iter()
                            .all(|e| progress.completed_unskipped(&e.lesson));
                    all.then(|| Certificate {
                        title,
                        lessons: lessons
                            .iter()
                            .map(|e| e.lesson.title(lang).to_owned())
                            .collect(),
                    })
                };
                // Courses and levels whose lessons are all completed but not all on one's own:
                // the page names what to do again.
                let mut redo: Vec<(String, Vec<String>)> = Vec::new();
                // Ids already named for a course, so a level need not list them again.
                let mut named_redo: Vec<String> = Vec::new();
                // Levels whose lessons to redo are all named above.
                let mut redo_above: Vec<String> = Vec::new();
                let mut note_redo = |title: &str, lessons: &[&Entry], level: bool| {
                    let done = !lessons.is_empty()
                        && lessons
                            .iter()
                            .all(|e| progress.standing(&e.lesson) == Standing::Completed);
                    let dirty: Vec<&Entry> = lessons
                        .iter()
                        .copied()
                        .filter(|e| done && !progress.completed_unskipped(&e.lesson))
                        .collect();
                    if dirty.is_empty() {
                        return;
                    }
                    if level && dirty.iter().all(|e| named_redo.contains(&e.lesson.id)) {
                        redo_above.push(title.to_owned());
                        return;
                    }
                    named_redo.extend(dirty.iter().map(|e| e.lesson.id.clone()));
                    let titles = dirty.iter().map(|e| e.lesson.title(lang).to_owned());
                    redo.push((title.to_owned(), titles.collect()));
                };
                // Courses and levels with every lesson completed.
                let mut earned: Vec<Certificate> = Vec::new();
                for programme in &catalog.programmes {
                    for course in &programme.courses {
                        let lessons: Vec<&Entry> = course
                            .path
                            .as_deref()
                            .and_then(|id| catalog.paths.iter().find(|p| p.id == id))
                            .map(|p| catalog.path_lessons(p, false).collect())
                            .unwrap_or_default();
                        let title = format!("{} {}", course.code, course.title(lang));
                        if catalog.course_written(course) {
                            note_redo(&title, &lessons, false);
                            earned.extend(certificate(title, lessons));
                        }
                    }
                    let title = programme.title(lang).to_owned();
                    if catalog.level_written(programme) {
                        let lessons = catalog.level_lessons(programme);
                        note_redo(&title, &lessons, true);
                        earned.extend(certificate(title, lessons));
                    }
                }
                let mut unwritten = catalog.programmes.iter().any(|p| !catalog.level_written(p));
                // The courses of the add-ons stand in no level; the same rule holds for them.
                for path in self
                    .learn
                    .pack_reports
                    .iter()
                    .filter_map(|r| r.course.as_deref())
                    .filter_map(|id| catalog.paths.iter().find(|p| p.id == id))
                    .filter(|p| {
                        !catalog
                            .programmes
                            .iter()
                            .any(|g| g.courses.iter().any(|c| c.path.as_deref() == Some(&p.id)))
                    })
                {
                    if catalog.path_written(path) {
                        let lessons: Vec<&Entry> = catalog.path_lessons(path, false).collect();
                        note_redo(path.title(lang), &lessons, false);
                        earned.extend(certificate(path.title(lang).to_owned(), lessons));
                    } else {
                        unwritten = true;
                    }
                }
                // Said also beside certificates: someone who did every lesson there is would
                // otherwise not know why a course or level has none.
                if unwritten {
                    ui.weak(self.learn.say("certificate_unwritten"));
                }
                // The rule, always: without it a course done with one skip is missing
                // without a reason.
                ui.weak(self.learn.say("certificate_none"));
                for (course, lessons) in &redo {
                    ui.label(
                        egui::RichText::new(self.learn.say_with(
                            "certificate_redo",
                            &[("course", course), ("lessons", &lessons.join("; "))],
                        ))
                        .color(m.text),
                    );
                }
                for level in &redo_above {
                    ui.label(
                        egui::RichText::new(
                            self.learn
                                .say_with("certificate_redo_above", &[("level", level)]),
                        )
                        .color(m.text),
                    );
                }
                if !earned.is_empty() {
                    ui.horizontal(|ui| {
                        ui.label(self.learn.say("certificate_name"));
                        ui.add(
                            egui::TextEdit::singleline(&mut name)
                                .char_limit(50)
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
                        named(ui, &mut |ui| {
                            if ui.link(track.title(lang)).clicked() {
                                open = Some(track.id.clone());
                            }
                        });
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
                    // All of them, most practised first: the page scrolls.
                    for (name, n) in &skills {
                        let chip = match n {
                            1 => name.clone(),
                            n => format!("{name} \u{d7}{n}"),
                        };
                        // One widget each, so a chip that does not fit goes to the next line.
                        ui.add(
                            egui::Button::new(egui::RichText::new(chip).color(m.text))
                                .sense(egui::Sense::hover())
                                .fill(egui::Color32::TRANSPARENT)
                                .stroke(egui::Stroke::new(1.0, m.edge))
                                .corner_radius(8),
                        );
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
                // Questions not due yet, of lessons that are still there.
                let today = today();
                let waiting: Vec<&str> = progress
                    .missed
                    .iter()
                    .filter(|q| q.due.as_str() > today.as_str())
                    .filter(|q| {
                        catalog.get(&q.lesson).is_some_and(|e| {
                            e.lesson
                                .steps
                                .iter()
                                .any(|s| s.id == q.step && s.predict.is_some())
                        })
                    })
                    .map(|q| q.due.as_str())
                    .collect();
                if let Some(next) = waiting.iter().min() {
                    ui.add_space(14.0);
                    ui.weak(self.learn.say_with(
                        "progress_waiting",
                        &[("n", &waiting.len().to_string()), ("date", next)],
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
