//! A person's progress (design §8): one small JSON file, local, never
//! uploaded. The application chooses the path (`learn.json` under the
//! user's config folder) and the date; this module only reads and writes.

use std::collections::BTreeMap;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::lesson::Lesson;
use crate::runner::{Phase, Run};

/// The progress file layout this build reads and writes.
pub const FORMAT: u32 = 1;

/// Days until a missed question comes back: after the lesson, then after each right answer.
pub const REVIEW_DAYS: [u32; 3] = [2, 7, 21];

/// A question answered wrong, waiting to be asked again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Missed {
    pub lesson: String,
    pub step: String,
    /// `YYYY-MM-DD` from which it is asked.
    pub due: String,
    /// Right answers in a row in the review.
    #[serde(default)]
    pub right: u8,
}

/// How far one lesson is.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LessonProgress {
    /// The lesson's `version` when this was recorded.
    pub version: u32,
    pub done: Vec<String>,
    pub skipped: Vec<String>,
    /// The step that was open.
    pub current: Option<String>,
    /// `YYYY-MM-DD` of the last time every step was behind the person.
    pub completed: Option<String>,
    /// "Do it for me" did part of the latest run.
    pub helped: bool,
    /// Whether it was ever completed, in this version, with no skipped step and no "Do it for
    /// me". A record from before this was kept has none.
    pub unskipped: Option<bool>,
}

/// What the Learn window shows for a lesson.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    NotStarted,
    InProgress {
        behind: usize,
        total: usize,
    },
    Completed,
    /// The author changed the lesson since the person did it.
    Updated,
}

/// Every lesson's progress.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    pub format: u32,
    pub lessons: BTreeMap<String, LessonProgress>,
    /// The last grading of each capstone and self-check, by lesson id.
    #[serde(default)]
    pub grades: crate::grade::Grades,
    /// The completion record: programme id to the `YYYY-MM-DD` it was earned.
    #[serde(default)]
    pub programmes: BTreeMap<String, String>,
    /// Questions answered wrong, waiting to be asked again.
    #[serde(default)]
    pub missed: Vec<Missed>,
    /// The learner's own notes: lesson id to step id to text.
    #[serde(default)]
    pub notes: BTreeMap<String, BTreeMap<String, String>>,
    /// The name the learner typed for their certificates.
    #[serde(default)]
    pub certificate_name: String,
    /// The lesson recorded last, which Continue goes back to.
    #[serde(default)]
    pub last: Option<String>,
}

impl Default for Progress {
    fn default() -> Self {
        Progress {
            format: FORMAT,
            lessons: BTreeMap::new(),
            grades: BTreeMap::new(),
            programmes: BTreeMap::new(),
            missed: Vec::new(),
            notes: BTreeMap::new(),
            certificate_name: String::new(),
            last: None,
        }
    }
}

/// Renames a file the program cannot use to `<name>.bad`.
fn set_aside(path: &Path) {
    let mut bad = path.as_os_str().to_owned();
    bad.push(".bad");
    let _ = std::fs::rename(path, bad);
}

impl Progress {
    /// Reads the file. A missing file is a fresh start. A file that does not
    /// parse, or is from a newer build, is renamed to `<name>.bad` and
    /// replaced by a fresh start: the app never fails over it.
    pub fn load(path: &Path) -> Progress {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Progress::default(),
            // Present but unreadable (not UTF-8, say): set it aside too.
            Err(_) => {
                set_aside(path);
                return Progress::default();
            }
        };
        match serde_json::from_str::<Progress>(&text) {
            Ok(p) if p.format == FORMAT => p,
            _ => {
                set_aside(path);
                Progress::default()
            }
        }
    }

    /// Writes the file by writing a sibling and renaming it over, so a
    /// crash leaves the old file or the new one.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut temp = path.as_os_str().to_owned();
        temp.push(".tmp");
        let text = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        std::fs::write(&temp, text)?;
        std::fs::rename(&temp, path)
    }

    pub fn of(&self, lesson_id: &str) -> Option<&LessonProgress> {
        self.lessons.get(lesson_id)
    }

    /// Where the person stands in a lesson.
    pub fn standing(&self, lesson: &Lesson) -> Standing {
        let Some(p) = self.lessons.get(&lesson.id) else {
            return Standing::NotStarted;
        };
        if p.version != lesson.version {
            return Standing::Updated;
        }
        if p.completed.is_some() {
            return Standing::Completed;
        }
        let behind = lesson
            .steps
            .iter()
            .filter(|s| p.done.contains(&s.id) || p.skipped.contains(&s.id))
            .count();
        if behind == 0 && p.current.is_none() {
            Standing::NotStarted
        } else {
            Standing::InProgress {
                behind,
                total: lesson.steps.len(),
            }
        }
    }

    /// Whether this version of the lesson was left part way, a new run of a finished one too.
    pub fn part_way(&self, lesson: &Lesson) -> bool {
        match self.standing(lesson) {
            Standing::InProgress { .. } => true,
            // Stepping Back from the last step leaves every step done: that is not part way.
            Standing::Completed => self.of(&lesson.id).is_some_and(|p| {
                p.current.is_some()
                    && lesson
                        .steps
                        .iter()
                        .any(|s| !p.done.contains(&s.id) && !p.skipped.contains(&s.id))
            }),
            _ => false,
        }
    }

    /// Stores a run's state. `today` is `YYYY-MM-DD`, used when the run has
    /// just finished.
    pub fn record(&mut self, run: &Run, today: &str) {
        let lesson = run.lesson();
        self.last = Some(lesson.id.clone());
        let previous = self.lessons.get(&lesson.id);
        // A capstone or self-check is passed by its own checks: a skipped
        // step ("Do it for me") never completes it.
        let earned = !lesson.kind.is_graded() || run.skipped().is_empty();
        let completed = if run.phase() == Phase::Finished && earned {
            Some(today.to_owned())
        } else {
            previous
                .filter(|p| p.version == lesson.version)
                .and_then(|p| p.completed.clone())
        };
        let same = previous.filter(|p| p.version == lesson.version);
        let was = same.and_then(|p| p.unskipped);
        let unskipped = if run.phase() == Phase::Finished {
            Some(was == Some(true) || (run.skipped().is_empty() && !run.helped()))
        } else {
            was.or_else(|| {
                same.filter(|p| p.completed.is_some())
                    .map(|p| p.skipped.is_empty() && !p.helped)
            })
        };
        self.lessons.insert(
            lesson.id.clone(),
            LessonProgress {
                unskipped,
                helped: run.helped(),
                version: lesson.version,
                done: run.done().to_vec(),
                skipped: run.skipped().to_vec(),
                current: run.step().map(|s| s.id.clone()),
                completed,
            },
        );
    }

    /// A run for a lesson, picking up where the person left off. A lesson
    /// that was completed (or updated) starts again from the first step, unless it was
    /// left half way through a new run.
    pub fn run_for(&self, lesson: std::sync::Arc<Lesson>) -> Run {
        match self.lessons.get(&lesson.id) {
            Some(p) if p.completed.is_none() || self.part_way(&lesson) => {
                let mut run = Run::resume(lesson, &p.done, &p.skipped, p.current.as_deref());
                if p.helped {
                    run.mark_helped();
                }
                run
            }
            _ => Run::new(lesson),
        }
    }

    /// The learner's note on a step.
    pub fn note(&self, lesson: &str, step: &str) -> Option<&str> {
        self.notes.get(lesson)?.get(step).map(String::as_str)
    }

    /// Keeps a note on a step; an empty one is removed.
    pub fn set_note(&mut self, lesson: &str, step: &str, text: &str) {
        if !text.trim().is_empty() {
            let notes = self.notes.entry(lesson.to_owned()).or_default();
            notes.insert(step.to_owned(), text.to_owned());
        } else if let Some(notes) = self.notes.get_mut(lesson) {
            notes.remove(step);
            if notes.is_empty() {
                self.notes.remove(lesson);
            }
        }
    }

    /// Completed, and at least once with no skipped step and no "Do it for me": what a
    /// certificate counts.
    pub fn completed_unskipped(&self, lesson: &crate::lesson::Lesson) -> bool {
        self.standing(lesson) == Standing::Completed
            && self
                .lessons
                .get(&lesson.id)
                .is_some_and(|p| p.unskipped.unwrap_or(p.skipped.is_empty() && !p.helped))
    }

    /// Keeps the grading of a capstone or self-check.
    pub fn record_grade(&mut self, lesson_id: &str, record: crate::grade::GradeRecord) {
        self.grades.insert(lesson_id.to_owned(), record);
    }

    /// Starts one lesson over. A lesson that was completed stays completed, with what a
    /// certificate counts, and its grade: the steps and the place in it go.
    pub fn reset(&mut self, lesson_id: &str) {
        match self.lessons.get_mut(lesson_id) {
            Some(p) if p.completed.is_some() => {
                p.unskipped = Some(p.unskipped.unwrap_or(p.skipped.is_empty() && !p.helped));
                p.done.clear();
                p.skipped.clear();
                p.current = None;
                p.helped = false;
            }
            _ => {
                self.lessons.remove(lesson_id);
                self.grades.remove(lesson_id);
            }
        }
    }

    pub fn reset_all(&mut self) {
        self.lessons.clear();
        self.grades.clear();
        self.programmes.clear();
        self.missed.clear();
        self.last = None;
    }

    /// A question was answered wrong in its lesson: it comes back from `due`, from the start of
    /// the schedule.
    pub fn miss(&mut self, lesson: &str, step: &str, due: &str) {
        self.forget_missed(lesson, step);
        self.missed.push(Missed {
            lesson: lesson.to_owned(),
            step: step.to_owned(),
            due: due.to_owned(),
            right: 0,
        });
    }

    /// The question is no longer waiting (answered right at the first try in its lesson).
    pub fn forget_missed(&mut self, lesson: &str, step: &str) {
        self.missed.retain(|m| m.lesson != lesson || m.step != step);
    }

    /// The questions to ask on `today` (`YYYY-MM-DD`), the longest waiting first.
    pub fn due(&self, today: &str) -> Vec<&Missed> {
        let mut due: Vec<&Missed> = self
            .missed
            .iter()
            .filter(|m| m.due.as_str() <= today)
            .collect();
        due.sort_by(|a, b| a.due.cmp(&b.due));
        due
    }

    /// An answer in the review. A right one puts the question further off each time and drops
    /// it after the last; a wrong one starts over tomorrow. `after` gives the date that many
    /// days from today.
    pub fn reviewed(
        &mut self,
        lesson: &str,
        step: &str,
        right: bool,
        after: impl Fn(u32) -> String,
    ) {
        let Some(at) = self
            .missed
            .iter()
            .position(|m| m.lesson == lesson && m.step == step)
        else {
            return;
        };
        let m = &mut self.missed[at];
        if right {
            m.right += 1;
            match REVIEW_DAYS.get(m.right as usize) {
                Some(days) => m.due = after(*days),
                None => {
                    self.missed.remove(at);
                }
            }
        } else {
            m.right = 0;
            m.due = after(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    const LESSON: &str = r#"
format = 1
id = "t"
version = 2
title = "T"
summary = "S"
track = "x"
[[step]]
id = "a"
title = "A"
text = "t"
[[step]]
id = "b"
title = "B"
text = "t"
"#;

    fn lesson() -> Arc<Lesson> {
        Arc::new(Lesson::parse(LESSON).unwrap())
    }

    #[test]
    fn a_completed_lesson_left_half_way_through_a_new_run_resumes_there() {
        let lesson = lesson();
        let mut progress = Progress::default();
        let mut run = progress.run_for(lesson.clone());
        while run.advance() {}
        progress.record(&run, "2026-10-15");
        let mut again = progress.run_for(lesson.clone());
        assert_eq!(again.step().unwrap().id, "a");
        assert!(again.advance());
        progress.record(&again, "2026-10-16");
        assert_eq!(progress.run_for(lesson).step().unwrap().id, "b");
    }

    #[test]
    fn a_finished_lesson_stepped_back_is_not_part_way() {
        let lesson = lesson();
        let mut progress = Progress::default();
        let mut run = progress.run_for(lesson.clone());
        while run.advance() {}
        progress.record(&run, "2026-10-15");
        assert!(run.back());
        progress.record(&run, "2026-10-15");
        assert!(!progress.part_way(&lesson));
        assert_eq!(progress.run_for(lesson).step().unwrap().id, "a");
    }

    #[test]
    fn standing_follows_the_run() {
        let lesson = lesson();
        let mut progress = Progress::default();
        assert_eq!(progress.standing(&lesson), Standing::NotStarted);
        let mut run = progress.run_for(lesson.clone());
        assert!(run.advance());
        progress.record(&run, "2026-10-15");
        assert_eq!(
            progress.standing(&lesson),
            Standing::InProgress {
                behind: 1,
                total: 2
            }
        );
        let resumed = progress.run_for(lesson.clone());
        assert_eq!(resumed.step().unwrap().id, "b");
        let mut run = resumed;
        assert!(run.advance());
        progress.record(&run, "2026-10-16");
        assert_eq!(progress.standing(&lesson), Standing::Completed);
        assert_eq!(
            progress.of("t").unwrap().completed.as_deref(),
            Some("2026-10-16")
        );
        // Doing it again starts from the top and keeps the completion date.
        let again = progress.run_for(lesson.clone());
        assert_eq!(again.index(), 0);
        let mut again = again;
        again.skip();
        progress.record(&again, "2026-10-17");
        assert_eq!(
            progress.of("t").unwrap().completed.as_deref(),
            Some("2026-10-16")
        );
    }

    #[test]
    fn an_edited_lesson_shows_as_updated_and_keeps_known_steps() {
        let lesson = lesson();
        let mut progress = Progress::default();
        progress.lessons.insert(
            "t".into(),
            LessonProgress {
                version: 1,
                done: vec!["a".into(), "removed".into()],
                ..LessonProgress::default()
            },
        );
        assert_eq!(progress.standing(&lesson), Standing::Updated);
        let run = progress.run_for(lesson);
        assert_eq!(run.done(), ["a"]);
        assert_eq!(run.step().unwrap().id, "b");
    }

    #[test]
    fn a_certificate_counts_only_a_run_with_no_skip_and_no_help() {
        // One step the person only reads, so Next finishes it without a skip.
        let reading = LESSON.split("[[step]]").next().unwrap().to_owned()
            + "[[step]]\nid = \"a\"\ntitle = \"A\"\ntext = \"t\"\n";
        let lesson = Arc::new(Lesson::parse(&reading).unwrap());
        let finished = |before: &Progress, skip: bool, help: bool| {
            let mut run = Run::new(lesson.clone());
            while run.phase() != Phase::Finished {
                if help {
                    run.mark_helped();
                }
                if skip || !run.advance() {
                    run.skip();
                }
            }
            let mut after = before.clone();
            after.record(&run, "2026-12-30");
            after
        };
        let empty = Progress::default();
        let skipped = finished(&empty, true, false);
        assert!(!skipped.completed_unskipped(&lesson));
        assert!(!finished(&empty, false, true).completed_unskipped(&lesson));
        let clean = finished(&empty, false, false);
        assert!(clean.completed_unskipped(&lesson));
        // A later run with a skip does not take it away.
        assert!(finished(&clean, true, false).completed_unskipped(&lesson));
        // Nor does "Restart lesson"; "Reset progress" clears it.
        let mut restarted = clean.clone();
        restarted.reset(&lesson.id);
        assert!(restarted.completed_unskipped(&lesson));
        assert!(restarted.of(&lesson.id).expect("kept").done.is_empty());
        restarted.reset_all();
        assert!(!restarted.completed_unskipped(&lesson));
        // A record from before the field keeps what it showed: a skip stays a skip.
        let mut old = skipped.clone();
        old.lessons.get_mut(&lesson.id).expect("record").unskipped = None;
        old.reset(&lesson.id);
        assert!(!old.completed_unskipped(&lesson));
    }

    #[test]
    fn a_file_that_is_not_text_is_set_aside() {
        let dir = std::env::temp_dir().join(format!("novo-learn-{}-bin", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("learn.json");
        std::fs::write(&path, [0xff, 0xfe, 0x00, 0x80]).unwrap();
        assert_eq!(Progress::load(&path), Progress::default());
        assert!(dir.join("learn.json.bad").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn save_and_load_round_trip() {
        let dir = std::env::temp_dir().join(format!("novo-learn-{}-rt", std::process::id()));
        let path = dir.join("learn.json");
        let lesson = lesson();
        let mut progress = Progress::default();
        let mut run = progress.run_for(lesson);
        run.skip();
        progress.record(&run, "2026-10-15");
        progress.save(&path).unwrap();
        assert_eq!(Progress::load(&path), progress);
        assert!(!dir.join("learn.json.tmp").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_bad_or_newer_file_is_set_aside() {
        let dir = std::env::temp_dir().join(format!("novo-learn-{}-bad", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("learn.json");
        for (i, text) in ["{ not json", "{\"format\": 9, \"lessons\": {}}"]
            .iter()
            .enumerate()
        {
            std::fs::write(&path, text).unwrap();
            assert_eq!(Progress::load(&path), Progress::default(), "case {i}");
            assert!(!path.exists());
            assert!(dir.join("learn.json.bad").exists());
        }
        assert_eq!(Progress::load(&path), Progress::default());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn reset_one_or_all() {
        let mut progress = Progress::default();
        progress
            .lessons
            .insert("a".into(), LessonProgress::default());
        progress
            .lessons
            .insert("b".into(), LessonProgress::default());
        progress.reset("a");
        assert!(progress.of("a").is_none());
        progress.reset_all();
        assert!(progress.lessons.is_empty());
    }
}

#[cfg(test)]
mod review_tests {
    use super::Progress;

    #[test]
    fn a_missed_question_comes_back_later_each_time_and_then_goes() {
        let mut p = Progress::default();
        p.miss("a", "q", "2026-01-03");
        assert!(p.due("2026-01-02").is_empty());
        assert_eq!(p.due("2026-01-03").len(), 1);
        let after = |days: u32| format!("2026-02-{days:02}");
        p.reviewed("a", "q", true, after);
        assert_eq!(p.missed[0].due, "2026-02-07");
        p.reviewed("a", "q", false, after);
        assert_eq!(
            (p.missed[0].due.as_str(), p.missed[0].right),
            ("2026-02-01", 0)
        );
        p.reviewed("a", "q", true, after);
        p.reviewed("a", "q", true, after);
        assert_eq!(p.missed[0].due, "2026-02-21");
        p.reviewed("a", "q", true, after);
        assert!(p.missed.is_empty());
    }

    #[test]
    fn a_note_is_kept_and_an_empty_one_removed() {
        let mut p = Progress::default();
        p.set_note("first", "intro", "F3 sits above S0");
        assert_eq!(p.note("first", "intro"), Some("F3 sits above S0"));
        p.set_note("first", "intro", "  ");
        assert_eq!(p.note("first", "intro"), None);
        assert!(p.notes.is_empty());
    }
}
