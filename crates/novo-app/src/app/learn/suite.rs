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

#[cfg(test)]
mod addon_tests;
mod addons;
mod certificate;
#[cfg(test)]
mod golden_tests;
mod progress;
mod review;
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

    /// Help > Learning paths: the topic itself, whatever page was open.
    pub(in crate::app) fn learn_open_topic(&mut self, id: String) {
        self.go(Section::Topic(id));
        self.learn.window = true;
    }

    fn go(&mut self, section: Section) {
        self.learn.all_lessons = false;
        self.learn.review_open = false;
        self.learn.progress_open = false;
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
        let words = goal_words(words);
        let pool: Vec<Entry> = pool
            .into_iter()
            .filter(|e| self.learn.level.is_none_or(|lv| e.lesson.level == lv))
            .collect();
        let has_all = |hay: &str| words.iter().all(|w| hay.contains(w));
        let named: Vec<Entry> = pool
            .iter()
            .filter(|e| has_all(&header_of(&e.lesson, lang)))
            .cloned()
            .collect();
        if !named.is_empty() || words.is_empty() {
            return named;
        }
        // Nothing is called that: look for a lesson whose steps teach it.
        pool.into_iter()
            .filter(|e| {
                let l = &e.lesson;
                let mut hay = header_of(l, lang);
                for step in &l.steps {
                    hay.push(' ');
                    hay.push_str(&step.title(lang).to_lowercase());
                    hay.push(' ');
                    hay.push_str(&without_markers(step.text(lang)).to_lowercase());
                }
                has_all(&hay)
            })
            .collect()
    }

    /// Whether the rows for `words` were found in the lessons' steps only, so the list can say so.
    pub(in crate::app) fn found_in_steps(&self, rows: &[Entry], words: &[String]) -> bool {
        let lang = self.learn.lang;
        let words = goal_words(words);
        !words.is_empty()
            && rows.first().is_some_and(|e| {
                let header = header_of(&e.lesson, lang);
                !words.iter().all(|w| header.contains(w))
            })
    }
}

/// What a lesson calls itself: title, summary and topics, in lower case.
fn header_of(l: &novo_learn::Lesson, lang: novo_learn::lesson::Lang) -> String {
    format!(
        "{} {} {}",
        l.title(lang),
        l.summary(lang),
        l.topics.join(" ")
    )
    .to_lowercase()
}

/// What was typed, as lower case words without the punctuation around them, so "how do i
/// wire?" asks the same as without the question mark.
pub(in crate::app) fn search_words(query: &str) -> Vec<String> {
    query
        .to_lowercase()
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| "?!.,;:\"'()".contains(c)))
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The words that say what the person is after: "how do I size a cable" is "size cable". A search
/// of filler words alone keeps them, so it is not taken for an empty one.
fn goal_words(words: &[String]) -> Vec<&str> {
    const FILLER: [&str; 20] = [
        "a", "an", "and", "can", "do", "for", "how", "i", "my", "of", "the", "to", "want", "de",
        "een", "het", "hoe", "ik", "van", "wil",
    ];
    let kept: Vec<&str> = words
        .iter()
        .map(String::as_str)
        .filter(|w| !FILLER.contains(w))
        .collect();
    if kept.is_empty() {
        words.iter().map(String::as_str).collect()
    } else {
        kept
    }
}

/// A step's text without its `{ui:..}` and `{key:..}` markers, which hold ids, not words.
fn without_markers(text: &str) -> String {
    let mut inside = false;
    text.chars()
        .filter(|c| {
            match c {
                '{' => inside = true,
                '}' => {
                    inside = false;
                    return false;
                }
                _ => {}
            }
            !inside
        })
        .collect()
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
