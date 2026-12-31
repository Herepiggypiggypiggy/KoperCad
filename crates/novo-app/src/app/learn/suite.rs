//! The Learning suite: the Learn window as a place to find your way, not a
//! list. A side rail names Home, the learning paths and the topics; Home
//! offers the lesson to do next and the paths as cards; a path or a topic
//! lists its lessons as cards with level, time, progress and what each builds
//! on. Search and the level chips narrow any of them. Prerequisites are shown
//! and never block a lesson.
//!
//! Every word comes from `assets/lessons/ui.toml`; colours from
//! `crate::theme::ui_palette()`. The window selects what it shows through
//! `LearnState::only_path` and `only_track` (neither: Home).

mod space;
pub(in crate::app) mod space_pages;

use eframe::egui;
use novo_learn::Entry;
use novo_learn::lesson::Level;
use novo_theme::icons;

use crate::app::NovoApp;
use crate::theme::ui_palette;

/// What the suite shows in its main area.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum Section {
    Home,
    Topic(String),
    Programme(String),
}

type Start = Option<(String, bool)>;

fn level_key(level: Level) -> &'static str {
    match level {
        Level::Beginner => "level_beginner",
        Level::Intermediate => "level_intermediate",
        Level::Advanced => "level_advanced",
    }
}

impl NovoApp {
    /// The card's list button: the Learn window, at the topic of the lesson
    /// on the card.
    pub(in crate::app) fn learn_contents(&mut self) {
        let track = self
            .learn
            .run
            .as_ref()
            .map(|r| r.lesson().track.clone())
            .filter(|t| self.learn.catalog.tracks.iter().any(|x| x.id == *t));
        self.go(match track {
            Some(id) => Section::Topic(id),
            None => Section::Home,
        });
        self.learn.filter.clear();
        self.learn.level = None;
        self.learn.window = true;
    }

    fn go(&mut self, section: Section) {
        self.learn.all_lessons = false;
        self.learn.only_path = None;
        self.learn.only_track = None;
        self.learn.programme = None;
        match section {
            Section::Home => {}
            Section::Programme(id) => self.learn.programme = Some(id),
            Section::Topic(id) => self.learn.only_track = Some(id),
        }
    }

    fn suite_footer(&mut self, ui: &mut egui::Ui, reload: &mut bool, reset: &mut bool) {
        ui.horizontal(|ui| {
            let reload_label = format!("{} {}", icons::ARROW_CLOCKWISE, self.learn.say("reload"));
            if ui.small_button(reload_label).clicked() {
                *reload = true;
            }
            if self.learn.confirm_reset {
                ui.label(self.learn.say("reset_confirm"));
                if ui.small_button(self.learn.say("yes_reset")).clicked() {
                    *reset = true;
                }
                if ui.small_button(self.learn.say("cancel")).clicked() {
                    self.learn.confirm_reset = false;
                }
            } else if ui
                .small_button(format!(
                    "{} {}",
                    icons::ARROW_COUNTER_CLOCKWISE,
                    self.learn.say("reset_progress")
                ))
                .clicked()
            {
                self.learn.confirm_reset = true;
            }
            let drafts_label = self.learn.say("show_drafts");
            ui.checkbox(&mut self.learn.show_drafts, drafts_label);
            if ui
                .small_button(format!(
                    "{} {}",
                    icons::MAGNIFYING_GLASS,
                    self.learn.say("design_review")
                ))
                .clicked()
            {
                self.wb.queued.push("help.design_review");
                // The review is a practice window of its own: the lessons window steps aside.
                self.learn.window = false;
                self.learn.window_drawn = false;
            }
        });
    }

    // ---- the rail ----------------------------------------------------

    // ---- the main area ---------------------------------------------

    /// Lessons that match the words and the level, within the section.
    pub(in crate::app) fn suite_matches(&self, section: &Section, words: &[String]) -> Vec<Entry> {
        let lang = self.learn.lang;
        let drafts = self.learn.show_drafts;
        let catalog = &self.learn.catalog;
        let pool: Vec<Entry> = match section {
            Section::Home => catalog.visible(drafts).cloned().collect(),
            Section::Topic(id) => catalog
                .visible(drafts)
                .filter(|e| e.lesson.track == *id)
                .cloned()
                .collect(),
            Section::Programme(id) => catalog
                .programme(id)
                .map(|g| {
                    g.courses
                        .iter()
                        .filter_map(|c| c.path.as_deref())
                        .filter_map(|pid| catalog.paths.iter().find(|p| p.id == pid))
                        .flat_map(|p| catalog.path_lessons(p, drafts).cloned())
                        .collect()
                })
                .unwrap_or_default(),
        };
        let mut found: Vec<Entry> = pool
            .into_iter()
            .filter(|e| self.learn.level.is_none_or(|lv| e.lesson.level == lv))
            .filter(|e| {
                let l = &e.lesson;
                if words.is_empty() {
                    return true;
                }
                // The name, the topics and what the steps say: "poke", "first motor" and
                // "remote" are words a learner remembers, not always words of the title.
                let mut hay = format!(
                    "{} {} {} {}",
                    l.title(lang),
                    l.summary(lang),
                    l.topics.join(" "),
                    l.id.replace('-', " ")
                );
                for step in &l.steps {
                    hay.push(' ');
                    hay.push_str(step.title(lang));
                    hay.push(' ');
                    hay.push_str(step.text(lang));
                }
                let hay = hay.to_lowercase();
                words.iter().all(|w| hay.contains(w.as_str()))
            })
            .collect();
        // A lesson whose title says what was typed comes before one that only
        // mentions it in a step: someone typing a title gets that lesson on top.
        if !words.is_empty() {
            let query = words.join(" ");
            found.sort_by_key(|e| {
                let title = e.lesson.title(lang).to_lowercase();
                if title == query {
                    0
                } else if words.iter().all(|w| title.contains(w.as_str())) {
                    1
                } else {
                    2
                }
            });
        }
        found
    }
}

/// A thin bar, `fraction` of it filled.
pub(in crate::app) fn progress_bar(ui: &mut egui::Ui, fraction: f32) {
    let p = ui_palette();
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 6.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(3), p.border_subtle);
    if fraction > 0.0 {
        let mut fill = rect;
        fill.set_width((rect.width() * fraction.clamp(0.0, 1.0)).max(6.0));
        let colour = if fraction >= 1.0 { p.success } else { p.accent };
        ui.painter()
            .rect_filled(fill, egui::CornerRadius::same(3), colour);
    }
}
