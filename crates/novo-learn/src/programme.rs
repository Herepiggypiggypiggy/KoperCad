//! Programmes (docs/learning/CURRICULUM.md sections 1 and 2): the ladder
//! Lead, Tin, Aluminium, Koper. A programme is an ordered list of courses
//! (each a learning path from `paths.toml`), a capstone lesson and a set of
//! self-check lessons. Progress is computed from the lessons; the only thing
//! stored on top is the completion record, local like the rest.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::catalog::LearningPath;
use crate::catalog::{Catalog, Entry, TrackSummary};
use crate::lesson::{Lang, Status};
use crate::progress::{Progress, Standing};

/// One course: an ordered learning path with a course code.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Course {
    /// `LEA-101`.
    pub code: String,
    pub title: String,
    #[serde(default)]
    pub title_nl: Option<String>,
    /// The learning path that holds the lessons. A course without one is
    /// planned: listed, not yet written, and it keeps the programme open.
    #[serde(default)]
    pub path: Option<String>,
    /// 1 or 2 for a course that sits in a side lane of the path (the Learn
    /// screen splits the path there and joins it again); none for a course on
    /// the main path. A run of lane courses is one fork: lane 1 first, then
    /// lane 2. Lanes are a way of drawing, never a lock.
    #[serde(default)]
    pub lane: Option<u8>,
}

impl Course {
    pub fn title(&self, lang: Lang) -> &str {
        match (lang, &self.title_nl) {
            (Lang::Nl, Some(nl)) => nl,
            _ => &self.title,
        }
    }
}

/// One rung of the ladder.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Programme {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub title_nl: Option<String>,
    /// The level band, `1xx`.
    pub band: String,
    #[serde(default)]
    pub who: String,
    #[serde(default)]
    pub who_nl: Option<String>,
    /// Entry criteria, one line.
    #[serde(default)]
    pub entry: String,
    #[serde(default)]
    pub entry_nl: Option<String>,
    /// Exit criteria, one line.
    #[serde(default)]
    pub exit: String,
    #[serde(default)]
    pub exit_nl: Option<String>,
    /// The programme to finish first: advice, never a lock.
    #[serde(default)]
    pub requires: Option<String>,
    /// The capstone lesson id.
    #[serde(default)]
    pub capstone: Option<String>,
    /// The self-check lesson ids.
    #[serde(default)]
    pub selfcheck: Vec<String>,
    #[serde(default, rename = "course")]
    pub courses: Vec<Course>,
}

fn pick<'a>(en: &'a str, nl: &'a Option<String>, lang: Lang) -> &'a str {
    match (lang, nl) {
        (Lang::Nl, Some(nl)) => nl,
        _ => en,
    }
}

impl Programme {
    pub fn title(&self, lang: Lang) -> &str {
        pick(&self.title, &self.title_nl, lang)
    }
    pub fn who(&self, lang: Lang) -> &str {
        pick(&self.who, &self.who_nl, lang)
    }
    pub fn entry(&self, lang: Lang) -> &str {
        pick(&self.entry, &self.entry_nl, lang)
    }
    pub fn exit(&self, lang: Lang) -> &str {
        pick(&self.exit, &self.exit_nl, lang)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProgrammesFile {
    #[serde(default)]
    pub programme: Vec<Programme>,
}

/// How far a person is through one course.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CourseStanding {
    pub code: String,
    pub path: Option<String>,
    pub done: usize,
    pub total: usize,
    /// No path yet, or a path with no lesson to show.
    pub planned: bool,
}

impl CourseStanding {
    pub fn complete(&self) -> bool {
        !self.planned && self.total > 0 && self.done == self.total
    }
}

/// What the next step of a programme is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// A lesson of a course.
    Lesson(String),
    /// The capstone.
    Capstone(String),
    /// A self-check.
    Selfcheck(String),
}

impl Next {
    pub fn lesson_id(&self) -> &str {
        match self {
            Next::Lesson(id) | Next::Capstone(id) | Next::Selfcheck(id) => id,
        }
    }
}

/// A person's standing in one programme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgrammeStanding {
    pub courses: Vec<CourseStanding>,
    pub capstone: Option<Standing>,
    pub selfchecks_done: usize,
    pub selfchecks_total: usize,
    /// Everything listed is done; the completion record is earned.
    pub complete: bool,
    pub next: Option<Next>,
}

impl ProgrammeStanding {
    pub fn courses_done(&self) -> usize {
        self.courses.iter().filter(|c| c.complete()).count()
    }
}

impl Catalog {
    pub fn programme(&self, id: &str) -> Option<&Programme> {
        self.programmes.iter().find(|p| p.id == id)
    }

    /// Lessons done and in all for one course.
    pub fn course_summary(
        &self,
        progress: &Progress,
        course: &Course,
        show_drafts: bool,
    ) -> TrackSummary {
        match course
            .path
            .as_deref()
            .and_then(|id| self.paths.iter().find(|p| p.id == id))
        {
            Some(path) => self.path_summary(progress, path, show_drafts),
            None => TrackSummary::default(),
        }
    }

    /// The level rows of the progress page: whether each lesson is completed, per programme
    /// (courses, capstone and self-checks), then the lessons in no programme. Each lesson is in
    /// exactly one row, the first that holds it, so the rows add up to the number of lessons.
    pub fn level_rows<'a>(
        &'a self,
        progress: &Progress,
        show_drafts: bool,
    ) -> Vec<(Option<&'a Programme>, Vec<bool>)> {
        let mut rest: BTreeMap<&str, bool> = self
            .visible(show_drafts)
            .map(|e| {
                let done = progress.standing(&e.lesson) == Standing::Completed;
                (e.lesson.id.as_str(), done)
            })
            .collect();
        let mut rows = Vec::new();
        for programme in &self.programmes {
            let lessons = programme
                .courses
                .iter()
                .filter_map(|c| c.path.as_deref())
                .filter_map(|id| self.paths.iter().find(|p| p.id == id))
                .flat_map(|p| p.lessons.iter())
                .chain(programme.capstone.iter())
                .chain(programme.selfcheck.iter())
                .filter_map(|id| rest.remove(id.as_str()))
                .collect();
            rows.push((Some(programme), lessons));
        }
        if !rest.is_empty() {
            rows.push((None, rest.into_values().collect()));
        }
        rows
    }

    /// The lessons a level's certificate asks for: its courses, capstone and self-checks, each
    /// once, without drafts.
    pub fn level_lessons<'a>(&'a self, programme: &'a Programme) -> Vec<&'a Entry> {
        let mut seen = BTreeSet::new();
        programme
            .courses
            .iter()
            .filter_map(|c| c.path.as_deref())
            .filter_map(|id| self.paths.iter().find(|p| p.id == id))
            .flat_map(|p| p.lessons.iter())
            .chain(programme.capstone.iter())
            .chain(programme.selfcheck.iter())
            .filter(|id| seen.insert(id.as_str()))
            .filter_map(|id| self.visible(false).find(|e| &e.lesson.id == id))
            .collect()
    }

    /// Whether every lesson a course lists is written: a certificate never stands for a course
    /// with planned lessons still to come. Retired lessons are left out.
    pub fn course_written(&self, course: &Course) -> bool {
        course
            .path
            .as_deref()
            .and_then(|id| self.paths.iter().find(|p| p.id == id))
            .is_some_and(|p| self.path_written(p))
    }

    /// The same for a learning path, such as the course of an add-on.
    pub fn path_written(&self, path: &LearningPath) -> bool {
        !path.lessons.is_empty() && path.lessons.iter().all(|id| self.written(id))
    }

    /// Whether all courses, the capstone and the self-checks of a level are written.
    pub fn level_written(&self, programme: &Programme) -> bool {
        programme.courses.iter().all(|c| self.course_written(c))
            && programme
                .capstone
                .iter()
                .chain(&programme.selfcheck)
                .all(|id| self.written(id))
    }

    fn written(&self, id: &str) -> bool {
        self.get(id)
            .is_some_and(|e| e.lesson.status != Status::Draft)
    }

    /// Where a person stands in a programme.
    pub fn programme_standing(
        &self,
        progress: &Progress,
        programme: &Programme,
        show_drafts: bool,
    ) -> ProgrammeStanding {
        let courses: Vec<CourseStanding> = programme
            .courses
            .iter()
            .map(|c| {
                let sum = self.course_summary(progress, c, show_drafts);
                CourseStanding {
                    code: c.code.clone(),
                    path: c.path.clone(),
                    done: sum.done,
                    total: sum.total,
                    planned: c.path.is_none() || sum.total == 0,
                }
            })
            .collect();
        let standing_of = |id: &str| {
            self.get(id)
                .filter(|e| e.lesson.status != Status::Retired)
                .map(|e| progress.standing(&e.lesson))
        };
        let capstone = programme.capstone.as_deref().and_then(standing_of);
        let selfchecks_total = programme.selfcheck.len();
        let selfchecks_done = programme
            .selfcheck
            .iter()
            .filter(|id| standing_of(id) == Some(Standing::Completed))
            .count();
        let capstone_ok = programme.capstone.is_none() || capstone == Some(Standing::Completed);
        let complete = !courses.is_empty()
            && courses.iter().all(CourseStanding::complete)
            && capstone_ok
            && selfchecks_done == selfchecks_total;
        let next = self.programme_next(progress, programme, &courses, show_drafts);
        ProgrammeStanding {
            courses,
            capstone,
            selfchecks_done,
            selfchecks_total,
            complete,
            next,
        }
    }

    fn programme_next(
        &self,
        progress: &Progress,
        programme: &Programme,
        courses: &[CourseStanding],
        show_drafts: bool,
    ) -> Option<Next> {
        for (course, standing) in programme.courses.iter().zip(courses) {
            if standing.complete() || standing.planned {
                continue;
            }
            let path = course
                .path
                .as_deref()
                .and_then(|id| self.paths.iter().find(|p| p.id == id))?;
            if let Some(e) = self.path_next(progress, path, show_drafts) {
                return Some(Next::Lesson(e.lesson.id.clone()));
            }
        }
        let open = |id: &String| {
            self.get(id).is_some_and(|e| {
                e.lesson.status != Status::Retired
                    && progress.standing(&e.lesson) != Standing::Completed
            })
        };
        if let Some(id) = programme.capstone.as_ref().filter(|id| open(id)) {
            return Some(Next::Capstone(id.clone()));
        }
        programme
            .selfcheck
            .iter()
            .find(|id| open(id))
            .map(|id| Next::Selfcheck(id.clone()))
    }

    /// Problems in `programmes.toml`, as notes.
    pub(crate) fn programme_notes(&self) -> Vec<String> {
        let mut notes = Vec::new();
        for p in &self.programmes {
            let at = |why: String| format!("programmes.toml: programme `{}` {why}", p.id);
            if let Some(r) = &p.requires
                && self.programme(r).is_none()
            {
                notes.push(at(format!("requires unknown programme `{r}`")));
            }
            for c in &p.courses {
                if c.lane.is_some_and(|l| !(1..=2).contains(&l)) {
                    notes.push(at(format!(
                        "course `{}` has a lane other than 1 or 2",
                        c.code
                    )));
                }
                if let Some(path) = &c.path
                    && !self.paths.iter().any(|x| x.id == *path)
                {
                    notes.push(at(format!(
                        "course `{}` names unknown path `{path}`",
                        c.code
                    )));
                }
            }
            let kinds = [
                (p.capstone.iter().collect::<Vec<_>>(), crate::Kind::Capstone),
                (
                    p.selfcheck.iter().collect::<Vec<_>>(),
                    crate::Kind::Selfcheck,
                ),
            ];
            for (ids, kind) in kinds {
                for id in ids {
                    match self.get(id) {
                        None => notes.push(at(format!("names unknown lesson `{id}`"))),
                        Some(e) if e.lesson.kind != kind => {
                            notes.push(at(format!("lesson `{id}` is not a {kind:?} lesson")))
                        }
                        Some(_) => {}
                    }
                }
            }
        }
        notes
    }
}

impl Progress {
    /// Earns the completion record of every programme that is now complete
    /// and not recorded yet. Returns the ids earned. Once earned, the record
    /// stays even if a lesson later changes.
    pub fn award(&mut self, catalog: &Catalog, today: &str) -> Vec<String> {
        let mut earned = Vec::new();
        for p in &catalog.programmes {
            if self.programmes.contains_key(&p.id) {
                continue;
            }
            if catalog.programme_standing(self, p, false).complete {
                self.programmes.insert(p.id.clone(), today.to_owned());
                earned.push(p.id.clone());
            }
        }
        earned
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Files;
    use crate::check::Facts;
    use crate::grade::grade;
    use crate::runner::Run;
    use novo_core::Project;

    fn lesson(id: &str, kind: &str, extra: &str, expect: &str) -> String {
        format!(
            r#"
format = 1
id = "{id}"
version = 1
title = "{id}"
summary = "S"
track = "t"
kind = "{kind}"
{extra}
[[step]]
id = "a"
title = "A"
text = "t"
{expect}
"#
        )
    }

    fn files() -> Files {
        let mut f = Files::new();
        f.insert(
            "tracks.toml".into(),
            "[[track]]\nid=\"t\"\ntitle=\"T\"\n".into(),
        );
        f.insert(
            "paths.toml".into(),
            "[[path]]\nid=\"p1\"\ntitle=\"P1\"\nlessons=[\"one\"]\n".into(),
        );
        f.insert(
            "programmes.toml".into(),
            r#"
[[programme]]
id = "lead"
title = "Lead"
band = "1xx"
capstone = "cap"
selfcheck = ["sc"]
[[programme.course]]
code = "LEA-101"
title = "First"
path = "p1"
[[programme]]
id = "tin"
title = "Tin"
band = "2xx"
requires = "lead"
[[programme.course]]
code = "TIN-201"
title = "Planned"
"#
            .into(),
        );
        f.insert("one/lesson.toml".into(), lesson("one", "lesson", "", ""));
        f.insert(
            "cap/lesson.toml".into(),
            lesson(
                "cap",
                "capstone",
                "grade = [\"checks\", \"heat\"]",
                "expect = { all = [{ gate = \"checks\" }, { gate = \"heat\" }] }",
            ),
        );
        f.insert(
            "sc/lesson.toml".into(),
            lesson(
                "sc",
                "selfcheck",
                "grade = [\"calcs\"]",
                "expect = { gate = \"calcs\" }",
            ),
        );
        f
    }

    /// A stub capstone passes only when every gate it lists is green, and
    /// fails while one is red.
    #[test]
    fn a_stub_capstone_passes_and_fails_the_grading() {
        let catalog = Catalog::from_files(&files());
        assert!(catalog.notes.is_empty(), "{:?}", catalog.notes);
        assert!(catalog.rejected.is_empty(), "{:?}", catalog.rejected);
        let cap = catalog.get("cap").unwrap().lesson.clone();
        let project = Project::new("");
        let mut facts = Facts::default();
        facts.gates.insert("checks".into(), true);
        facts.gates.insert("heat".into(), false);
        let mut run = Run::new(cap.clone());
        run.update(&project, &facts);
        assert_ne!(run.phase(), crate::Phase::Finished);
        assert!(!grade(&cap, &facts).passed());
        facts.gates.insert("heat".into(), true);
        run.update(&project, &facts);
        assert_eq!(run.phase(), crate::Phase::Ticked);
        assert!(grade(&cap, &facts).passed());
    }

    #[test]
    fn skipping_does_not_pass_a_graded_lesson() {
        let catalog = Catalog::from_files(&files());
        let cap = catalog.get("cap").unwrap().lesson.clone();
        let mut run = Run::new(cap);
        run.skip();
        assert_eq!(run.phase(), crate::Phase::Finished);
        let mut progress = Progress::default();
        progress.record(&run, "2026-12-09");
        assert_ne!(
            progress.standing(&catalog.get("cap").unwrap().lesson),
            Standing::Completed
        );
    }

    #[test]
    fn a_programme_is_complete_only_when_everything_listed_is_done() {
        let catalog = Catalog::from_files(&files());
        let lead = catalog.programme("lead").unwrap();
        let mut progress = Progress::default();
        let s = catalog.programme_standing(&progress, lead, false);
        assert!(!s.complete);
        assert_eq!(s.next, Some(Next::Lesson("one".into())));
        let finish = |progress: &mut Progress, id: &str, gates: &[&str]| {
            let lesson = catalog.get(id).unwrap().lesson.clone();
            let mut facts = Facts::default();
            for g in gates {
                facts.gates.insert((*g).into(), true);
            }
            let mut run = Run::new(lesson);
            run.update(&Project::new(""), &facts);
            while run.phase() != crate::Phase::Finished {
                run.advance();
            }
            progress.record(&run, "2026-12-09");
        };
        finish(&mut progress, "one", &[]);
        let s = catalog.programme_standing(&progress, lead, false);
        assert_eq!(s.courses_done(), 1);
        assert_eq!(s.next, Some(Next::Capstone("cap".into())));
        assert!(progress.award(&catalog, "2026-12-09").is_empty());
        finish(&mut progress, "cap", &["checks", "heat"]);
        finish(&mut progress, "sc", &["calcs"]);
        let s = catalog.programme_standing(&progress, lead, false);
        assert!(s.complete);
        assert_eq!(s.next, None);
        assert_eq!(progress.award(&catalog, "2026-12-09"), ["lead"]);
        assert!(progress.award(&catalog, "2026-12-10").is_empty());
        // A planned course keeps its programme open.
        let tin = catalog.programme("tin").unwrap();
        assert!(!catalog.programme_standing(&progress, tin, false).complete);
    }

    #[test]
    fn a_programme_naming_a_missing_lesson_or_path_is_noted() {
        let mut f = files();
        f.insert(
            "programmes.toml".into(),
            "[[programme]]\nid=\"x\"\ntitle=\"X\"\nband=\"1xx\"\ncapstone=\"nope\"\nrequires=\"y\"\n[[programme.course]]\ncode=\"X-1\"\ntitle=\"c\"\npath=\"nopath\"\n".into(),
        );
        let catalog = Catalog::from_files(&f);
        assert_eq!(catalog.notes.len(), 3, "{:?}", catalog.notes);
    }

    #[test]
    fn a_self_check_with_hints_or_a_bad_gate_does_not_parse() {
        let hinted = lesson("h", "selfcheck", "grade = [\"calcs\"]", "hints = [\"x\"]");
        assert!(crate::Lesson::parse(&hinted).is_err());
        let bad = lesson("b", "capstone", "grade = [\"mood\"]", "");
        assert!(crate::Lesson::parse(&bad).is_err());
        let none = lesson("n", "capstone", "", "");
        assert!(crate::Lesson::parse(&none).is_err());
        let stray = lesson("s", "lesson", "grade = [\"heat\"]", "");
        assert!(crate::Lesson::parse(&stray).is_err());
    }
}
