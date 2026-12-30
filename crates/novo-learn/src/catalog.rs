//! The set of lessons (design §1): tracks, glossary and lesson folders read
//! from a map of files, so the same code serves the lessons embedded in the
//! program, a folder on disk and the tests.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use serde::Deserialize;

use crate::lesson::{Lang, Lesson, LessonError, Status};
use crate::progress::{Progress, Standing};

/// Text files by path relative to the lessons folder, `/` separated:
/// `tracks.toml`, `glossary.toml`, `<id>/lesson.toml`, `<id>/project.json`.
pub type Files = BTreeMap<String, String>;

/// Largest `lesson.toml`, `tracks.toml` or `glossary.toml` read.
pub const MAX_TEXT_FILE_BYTES: u64 = 64 * 1024;
/// Largest sample project read.
pub const MAX_PROJECT_BYTES: u64 = 2 * 1024 * 1024;
/// Deepest folder level read below the lessons folder.
pub const MAX_DEPTH: usize = 3;
/// Most files read from one folder.
pub const MAX_FILES: usize = 2000;

/// Reads a lessons folder into [`Files`]. Only `.toml` and `.json` files
/// are read. A folder may be a person's own (`%APPDATA%\KoperCAD\lessons`)
/// and so is untrusted: symbolic links are not followed, a file over its
/// size limit or beyond [`MAX_FILES`] is skipped (and named in the returned
/// notes), and nothing outside `root` is ever read.
pub fn read_dir(root: &Path) -> std::io::Result<(Files, Vec<String>)> {
    fn walk(
        root: &Path,
        dir: &Path,
        out: &mut Files,
        notes: &mut Vec<String>,
        depth: usize,
    ) -> std::io::Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let path = entry?.path();
            let meta = std::fs::symlink_metadata(&path)?;
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                if depth >= MAX_DEPTH {
                    notes.push(format!(
                        "{}: skipped, folders nest too deep",
                        path.display()
                    ));
                    continue;
                }
                walk(root, &path, out, notes, depth + 1)?;
                continue;
            }
            let ext = path.extension().and_then(|e| e.to_str());
            if !matches!(ext, Some("toml" | "json")) {
                continue;
            }
            let key = path
                .strip_prefix(root)
                .map_err(std::io::Error::other)?
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            let limit = if ext == Some("json") {
                MAX_PROJECT_BYTES
            } else {
                MAX_TEXT_FILE_BYTES
            };
            if meta.len() > limit {
                notes.push(format!("{key}: skipped, larger than {limit} bytes"));
            } else if out.len() >= MAX_FILES {
                notes.push(format!("{key}: skipped, more than {MAX_FILES} files"));
            } else {
                match std::fs::read_to_string(&path) {
                    Ok(text) => {
                        out.insert(key, text);
                    }
                    Err(e) => notes.push(format!("{key}: skipped, {e}")),
                }
            }
        }
        Ok(())
    }
    let mut files = Files::new();
    let mut notes = Vec::new();
    walk(root, root, &mut files, &mut notes, 0)?;
    Ok((files, notes))
}

/// A group of lessons in the Learn window.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Track {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub title_nl: Option<String>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub summary_nl: Option<String>,
}

impl Track {
    pub fn title(&self, lang: Lang) -> &str {
        match (lang, &self.title_nl) {
            (Lang::Nl, Some(nl)) => nl,
            _ => &self.title,
        }
    }
}

/// A reading order across the tracks for one kind of person
/// (`paths.toml`). Only a list: progress comes from the lessons.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LearningPath {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub title_nl: Option<String>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub summary_nl: Option<String>,
    /// Where the path sits among the paths (`paths/<id>.toml`); paths of `paths.toml` come last.
    #[serde(default = "last_order")]
    pub order: i32,
    /// Lessons named by the path itself (`paths.toml`, add-on packs). The lessons of a path in
    /// `paths/<id>.toml` come from each lesson's own `paths` key.
    #[serde(default)]
    pub lessons: Vec<String>,
}

fn last_order() -> i32 {
    i32::MAX
}

impl LearningPath {
    pub fn title(&self, lang: Lang) -> &str {
        match (lang, &self.title_nl) {
            (Lang::Nl, Some(nl)) => nl,
            _ => &self.title,
        }
    }

    pub fn summary(&self, lang: Lang) -> &str {
        match (lang, &self.summary_nl) {
            (Lang::Nl, Some(nl)) => nl,
            _ => &self.summary,
        }
    }
}

/// A word explained once, for `{tip:term}`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Term {
    pub text: String,
    #[serde(default)]
    pub text_nl: Option<String>,
}

impl Term {
    pub fn text(&self, lang: Lang) -> &str {
        match (lang, &self.text_nl) {
            (Lang::Nl, Some(nl)) => nl,
            _ => &self.text,
        }
    }
}

/// Where a lesson's sample project comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectRef {
    /// The built-in motor starter, as Open example builds it.
    Example,
    /// A shipped example built from its spec (`@example:<id>`).
    Gallery(String),
    /// A fresh project with one empty page.
    Blank,
    /// A JSON project among the files, by its path.
    File(String),
}

/// A lesson with where it was found.
#[derive(Debug, Clone)]
pub struct Entry {
    pub lesson: Arc<Lesson>,
    /// The lesson's folder in the files.
    pub dir: String,
    /// `None` when the lesson names a file that is not there.
    pub project: Option<ProjectRef>,
    /// The finished drawing, when the lesson ships one and it is there.
    pub finished: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TracksFile {
    #[serde(default)]
    pub(crate) track: Vec<Track>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PathsFile {
    #[serde(default)]
    pub(crate) path: Vec<LearningPath>,
}

#[derive(Deserialize)]
pub(crate) struct GlossaryFile {
    #[serde(default)]
    pub(crate) term: BTreeMap<String, Term>,
}

/// How far a person is through one track.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TrackSummary {
    pub done: usize,
    pub total: usize,
    pub minutes: u32,
}

/// Every lesson that parsed, in Learn-window order, and what did not.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    pub tracks: Vec<Track>,
    pub paths: Vec<LearningPath>,
    /// The ladder (`programmes.toml`).
    pub programmes: Vec<crate::programme::Programme>,
    pub glossary: BTreeMap<String, Term>,
    pub entries: Vec<Entry>,
    /// Files that were refused: path and why.
    pub rejected: Vec<(String, LessonError)>,
    /// Problems in `tracks.toml` or `glossary.toml`.
    pub notes: Vec<String>,
}

impl Catalog {
    /// Builds the catalog. Lessons sort by track order, then `order`, then id.
    pub fn from_files(files: &Files) -> Catalog {
        let mut catalog = Catalog::default();
        if let Some(text) = files.get("tracks.toml") {
            match toml::from_str::<TracksFile>(text) {
                Ok(t) => catalog.tracks = t.track,
                Err(e) => catalog.notes.push(format!("tracks.toml: {e}")),
            }
        }
        if let Some(text) = files.get("paths.toml") {
            match toml::from_str::<PathsFile>(text) {
                Ok(p) => catalog.paths = p.path,
                Err(e) => catalog.notes.push(format!("paths.toml: {e}")),
            }
        }
        // One file per path and per programme and course: adding one never edits a shared list.
        for (key, text) in files {
            let parts: Vec<&str> = key.split('/').collect();
            let Some(stem) = key.strip_suffix(".toml") else {
                continue;
            };
            match parts.as_slice() {
                ["paths", _] => match toml::from_str::<LearningPath>(text) {
                    Ok(p) if stem == format!("paths/{}", p.id) => catalog.paths.push(p),
                    Ok(p) => catalog.notes.push(format!(
                        "{key}: the path id `{}` must be the file name",
                        p.id
                    )),
                    Err(e) => catalog.notes.push(format!("{key}: {e}")),
                },
                ["programmes", _] => match toml::from_str::<crate::programme::Programme>(text) {
                    Ok(p) if stem == format!("programmes/{}", p.id) => catalog.programmes.push(p),
                    Ok(p) => catalog.notes.push(format!(
                        "{key}: the programme id `{}` must be the file name",
                        p.id
                    )),
                    Err(e) => catalog.notes.push(format!("{key}: {e}")),
                },
                _ => {}
            }
        }
        if let Some(text) = files.get("programmes.toml") {
            match toml::from_str::<crate::programme::ProgrammesFile>(text) {
                Ok(p) => catalog.programmes.extend(p.programme),
                Err(e) => catalog.notes.push(format!("programmes.toml: {e}")),
            }
        }
        for (key, text) in files {
            let parts: Vec<&str> = key.split('/').collect();
            if let ["programmes", programme, file] = parts.as_slice()
                && file.ends_with(".toml")
            {
                match toml::from_str::<crate::programme::Course>(text) {
                    Ok(c) => match catalog.programmes.iter_mut().find(|p| p.id == *programme) {
                        Some(p) => p.courses.push(c),
                        None => catalog.notes.push(format!(
                            "{key}: no programme `{programme}` (programmes/{programme}.toml)"
                        )),
                    },
                    Err(e) => catalog.notes.push(format!("{key}: {e}")),
                }
            }
        }
        catalog.paths.sort_by_key(|p| p.order);
        catalog
            .programmes
            .sort_by(|a, b| (&a.band, &a.id).cmp(&(&b.band, &b.id)));
        for p in &mut catalog.programmes {
            p.courses.sort_by(|a, b| a.code.cmp(&b.code));
        }
        if let Some(text) = files.get("glossary.toml") {
            match toml::from_str::<GlossaryFile>(text) {
                Ok(g) => catalog.glossary = g.term,
                Err(e) => catalog.notes.push(format!("glossary.toml: {e}")),
            }
        }
        for (path, text) in files {
            let Some(dir) = path.strip_suffix("/lesson.toml") else {
                continue;
            };
            if dir.contains('/') {
                continue;
            }
            match Lesson::parse(text) {
                Ok(lesson) => {
                    if lesson.id != dir {
                        catalog.rejected.push((
                            path.clone(),
                            LessonError::Invalid {
                                place: format!("lesson `{}`", lesson.id),
                                why: format!("the id must be the folder name `{dir}`"),
                            },
                        ));
                        continue;
                    }
                    let project = resolve_project(files, dir, &lesson.project);
                    let finished = lesson
                        .finished
                        .as_deref()
                        .and_then(|f| resolve_project(files, dir, f))
                        .and_then(|r| match r {
                            ProjectRef::File(path) => Some(path),
                            _ => None,
                        });
                    catalog.entries.push(Entry {
                        lesson: Arc::new(lesson),
                        dir: dir.to_owned(),
                        project,
                        finished,
                    });
                }
                Err(e) => catalog.rejected.push((path.clone(), e)),
            }
        }
        let track_rank = |id: &str| {
            catalog
                .tracks
                .iter()
                .position(|t| t.id == id)
                .unwrap_or(usize::MAX)
        };
        catalog.entries.sort_by(|a, b| {
            (track_rank(&a.lesson.track), a.lesson.order, &a.lesson.id).cmp(&(
                track_rank(&b.lesson.track),
                b.lesson.order,
                &b.lesson.id,
            ))
        });
        // Lessons name their paths and their programme; the lists are built here.
        let mut slots: Vec<(String, i32, String)> = Vec::new();
        let mut closers: Vec<(String, String, crate::Kind, i32)> = Vec::new();
        for e in &catalog.entries {
            for slot in &e.lesson.paths {
                slots.push((slot.id.clone(), slot.order, e.lesson.id.clone()));
            }
            if let Some(programme) = &e.lesson.programme {
                closers.push((
                    programme.clone(),
                    e.lesson.id.clone(),
                    e.lesson.kind,
                    e.lesson.order,
                ));
            }
        }
        slots.sort_by(|a, b| (a.1, &a.2).cmp(&(b.1, &b.2)));
        for (path, _, id) in slots {
            match catalog.paths.iter_mut().find(|p| p.id == path) {
                Some(p) if p.lessons.contains(&id) => {}
                Some(p) => p.lessons.push(id),
                None => catalog
                    .notes
                    .push(format!("lesson `{id}`: names unknown path `{path}`")),
            }
        }
        closers.sort_by(|a, b| (a.3, &a.1).cmp(&(b.3, &b.1)));
        for (programme, id, kind, _) in closers {
            let Some(p) = catalog.programmes.iter_mut().find(|p| p.id == programme) else {
                catalog.notes.push(format!(
                    "lesson `{id}`: names unknown programme `{programme}`"
                ));
                continue;
            };
            match kind {
                crate::Kind::Capstone if p.capstone.is_none() => p.capstone = Some(id),
                crate::Kind::Capstone => catalog.notes.push(format!(
                    "lesson `{id}`: programme `{programme}` already has a capstone"
                )),
                crate::Kind::Selfcheck => {
                    if !p.selfcheck.contains(&id) {
                        p.selfcheck.push(id)
                    }
                }
                _ => catalog.notes.push(format!(
                    "lesson `{id}`: only a capstone or a self-check names a programme"
                )),
            }
        }
        let unknown: Vec<String> = catalog
            .paths
            .iter()
            .flat_map(|p| {
                p.lessons
                    .iter()
                    .filter(|id| catalog.get(id).is_none())
                    .map(move |id| {
                        format!("paths.toml: path `{}` names unknown lesson `{id}`", p.id)
                    })
            })
            .collect();
        catalog.notes.extend(unknown);
        let notes = catalog.programme_notes();
        catalog.notes.extend(notes);
        catalog
    }

    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.lesson.id == id)
    }

    /// The topics of the lessons the person completed, with how many of each,
    /// the most practised first (then by name). Spelling differences in case
    /// count as one topic, shown as it was first met.
    pub fn practised_topics(&self, progress: &Progress, show_drafts: bool) -> Vec<(String, usize)> {
        let mut seen: BTreeMap<String, (String, usize)> = BTreeMap::new();
        for e in self
            .visible(show_drafts)
            .filter(|e| progress.standing(&e.lesson) == Standing::Completed)
        {
            // Level names and course codes are how lessons are filed, not skills.
            for topic in e.lesson.topics.iter().filter(|t| !self.is_filing(t)) {
                seen.entry(topic.to_lowercase())
                    .or_insert_with(|| (topic.clone(), 0))
                    .1 += 1;
            }
        }
        let mut out: Vec<(String, usize)> = seen.into_values().collect();
        out.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
        });
        out
    }

    /// Whether a topic only says where a lesson is filed: a level or a course code.
    fn is_filing(&self, topic: &str) -> bool {
        let t = topic.to_lowercase();
        let code = ["lea", "tin", "alu", "kop"].iter().any(|level| {
            t.strip_prefix(level).is_some_and(|rest| {
                let n = rest.strip_prefix('-').unwrap_or(rest);
                !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())
            })
        });
        code || self.programmes.iter().any(|p| p.id == t)
    }

    /// The lessons to list: ready and early-access ones, drafts only when asked for.
    pub fn visible(&self, show_drafts: bool) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(move |e| {
            e.lesson.status != Status::Retired && (show_drafts || e.lesson.status != Status::Draft)
        })
    }

    /// The lesson to offer next: one under way, else the first lesson not
    /// done whose `needs` are all done, else the first not done at all.
    /// `None` when everything visible is done.
    pub fn next_lesson(&self, progress: &Progress, show_drafts: bool) -> Option<&Entry> {
        let todo: Vec<&Entry> = self
            .visible(show_drafts)
            .filter(|e| progress.standing(&e.lesson) != Standing::Completed)
            .collect();
        todo.iter()
            .find(|e| matches!(progress.standing(&e.lesson), Standing::InProgress { .. }))
            .or_else(|| {
                todo.iter()
                    .find(|e| self.unmet_needs(progress, &e.lesson).is_empty())
            })
            .or(todo.first())
            .copied()
    }

    /// The lessons `lesson` needs that are not done yet (ones the catalog
    /// does not hold are ignored).
    pub fn unmet_needs(&self, progress: &Progress, lesson: &Lesson) -> Vec<&Entry> {
        lesson
            .needs
            .iter()
            .filter_map(|id| self.get(id))
            .filter(|e| progress.standing(&e.lesson) != Standing::Completed)
            .collect()
    }

    /// Lessons done, lessons in all and their minutes, for one track.
    pub fn track_summary(
        &self,
        progress: &Progress,
        track: &str,
        show_drafts: bool,
    ) -> TrackSummary {
        let mut sum = TrackSummary::default();
        for e in self
            .visible(show_drafts)
            .filter(|e| e.lesson.track == track)
        {
            sum.total += 1;
            sum.minutes += e.lesson.minutes;
            if progress.standing(&e.lesson) == Standing::Completed {
                sum.done += 1;
            }
        }
        sum
    }

    /// The lessons of a path that are on offer, in the path's order.
    pub fn path_lessons<'a>(
        &'a self,
        path: &'a LearningPath,
        show_drafts: bool,
    ) -> impl Iterator<Item = &'a Entry> {
        path.lessons
            .iter()
            .filter_map(|id| self.get(id))
            .filter(move |e| {
                e.lesson.status != Status::Retired
                    && (show_drafts || e.lesson.status != Status::Draft)
            })
    }

    /// Lessons done, lessons in all and their minutes, for one path.
    pub fn path_summary(
        &self,
        progress: &Progress,
        path: &LearningPath,
        show_drafts: bool,
    ) -> TrackSummary {
        let mut sum = TrackSummary::default();
        for e in self.path_lessons(path, show_drafts) {
            sum.total += 1;
            sum.minutes += e.lesson.minutes;
            if progress.standing(&e.lesson) == Standing::Completed {
                sum.done += 1;
            }
        }
        sum
    }

    /// The lesson of a path to do next: one under way, else the first not
    /// done. `None` when the path is done or empty.
    pub fn path_next<'a>(
        &'a self,
        progress: &Progress,
        path: &'a LearningPath,
        show_drafts: bool,
    ) -> Option<&'a Entry> {
        let todo: Vec<&Entry> = self
            .path_lessons(path, show_drafts)
            .filter(|e| progress.standing(&e.lesson) != Standing::Completed)
            .collect();
        todo.iter()
            .find(|e| matches!(progress.standing(&e.lesson), Standing::InProgress { .. }))
            .or(todo.first())
            .copied()
    }

    /// Lessons that carry a topic, for the "Lesson: ..." links in panels.
    pub fn for_topic<'a>(&'a self, topic: &'a str) -> impl Iterator<Item = &'a Entry> {
        self.visible(false)
            .filter(move |e| e.lesson.topics.iter().any(|t| t == topic))
    }
}

/// Resolves `project` against the lesson folder: `..` may climb to a
/// sibling lesson's folder but never out of the lessons folder.
fn resolve_project(files: &Files, dir: &str, project: &str) -> Option<ProjectRef> {
    match project {
        "@example" => return Some(ProjectRef::Example),
        "@blank" => return Some(ProjectRef::Blank),
        other if other.starts_with("@example:") => {
            return Some(ProjectRef::Gallery(other["@example:".len()..].to_owned()));
        }
        _ => {}
    }
    let mut parts: Vec<&str> = vec![dir];
    for part in project.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    let path = parts.join("/");
    files.contains_key(&path).then_some(ProjectRef::File(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lesson(id: &str, track: &str, order: i32, project: &str, status: &str) -> String {
        format!(
            "format = 1\nid = \"{id}\"\nversion = 1\nstatus = \"{status}\"\ntitle = \"{id}\"\nsummary = \"s\"\ntrack = \"{track}\"\norder = {order}\nproject = \"{project}\"\ntopics = [\"wiring\"]\n[[step]]\nid = \"a\"\ntitle = \"A\"\ntext = \"t\"\n"
        )
    }

    fn files() -> Files {
        let mut f = Files::new();
        f.insert(
            "tracks.toml".into(),
            "[[track]]\nid = \"start\"\ntitle = \"Getting started\"\n[[track]]\nid = \"draw\"\ntitle = \"Drawing\"\n".into(),
        );
        f.insert(
            "glossary.toml".into(),
            "[term.pin]\ntext = \"A connection point.\"\ntext_nl = \"Een aansluitpunt.\"\n".into(),
        );
        f.insert(
            "wiring/lesson.toml".into(),
            lesson("wiring", "draw", 20, "project.json", "ready"),
        );
        f.insert("wiring/project.json".into(), "{}".into());
        f.insert(
            "tour/lesson.toml".into(),
            lesson("tour", "start", 10, "@example", "ready"),
        );
        f.insert(
            "later/lesson.toml".into(),
            lesson("later", "draw", 10, "../wiring/project.json", "draft"),
        );
        f.insert(
            "lost/lesson.toml".into(),
            lesson("lost", "draw", 30, "missing.json", "ready"),
        );
        f.insert(
            "wrong/lesson.toml".into(),
            lesson("other", "draw", 40, "@blank", "ready"),
        );
        f.insert(
            "broken/lesson.toml".into(),
            "format = 1\nid = \"broken\"".into(),
        );
        f
    }

    #[test]
    fn lessons_sort_by_track_then_order_and_bad_ones_are_set_aside() {
        let c = Catalog::from_files(&files());
        let ids: Vec<_> = c.entries.iter().map(|e| e.lesson.id.as_str()).collect();
        assert_eq!(ids, ["tour", "later", "wiring", "lost"]);
        let rejected: Vec<_> = c.rejected.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(rejected, ["broken/lesson.toml", "wrong/lesson.toml"]);
        assert!(c.notes.is_empty());
        assert_eq!(c.glossary["pin"].text(Lang::Nl), "Een aansluitpunt.");
    }

    #[test]
    fn projects_resolve_inside_the_lessons_folder() {
        let c = Catalog::from_files(&files());
        assert_eq!(c.get("tour").unwrap().project, Some(ProjectRef::Example));
        assert_eq!(
            c.get("wiring").unwrap().project,
            Some(ProjectRef::File("wiring/project.json".into()))
        );
        assert_eq!(
            c.get("later").unwrap().project,
            Some(ProjectRef::File("wiring/project.json".into()))
        );
        assert_eq!(c.get("lost").unwrap().project, None);
        assert_eq!(resolve_project(&files(), "a", "../../x.json"), None);
    }

    #[test]
    fn drafts_are_hidden_unless_asked_for() {
        let c = Catalog::from_files(&files());
        assert!(c.visible(false).all(|e| e.lesson.id != "later"));
        assert!(c.visible(true).any(|e| e.lesson.id == "later"));
        let topic: Vec<_> = c
            .for_topic("wiring")
            .map(|e| e.lesson.id.as_str())
            .collect();
        assert_eq!(topic, ["tour", "wiring", "lost"]);
    }

    #[test]
    fn a_broken_tracks_file_is_noted_not_fatal() {
        let mut f = files();
        f.insert("tracks.toml".into(), "[[track]]\nidd = 1".into());
        let c = Catalog::from_files(&f);
        assert_eq!(c.notes.len(), 1);
        assert_eq!(c.entries.len(), 4);
    }

    #[test]
    fn read_dir_is_careful_with_untrusted_folders() {
        let dir = std::env::temp_dir().join(format!("novo-learn-{}-big", std::process::id()));
        std::fs::create_dir_all(dir.join("a")).unwrap();
        std::fs::write(dir.join("a/lesson.toml"), "x").unwrap();
        let big = "x".repeat(usize::try_from(MAX_TEXT_FILE_BYTES).unwrap() + 1);
        std::fs::write(dir.join("a/huge.toml"), big).unwrap();
        #[cfg(unix)]
        {
            std::fs::write(dir.join("outside.toml"), "secret").unwrap();
            std::os::unix::fs::symlink(dir.join("outside.toml"), dir.join("a/link.toml")).unwrap();
            std::os::unix::fs::symlink(&dir, dir.join("a/loop")).unwrap();
        }
        let (files, notes) = read_dir(&dir.join("a")).unwrap();
        assert_eq!(
            files.keys().map(String::as_str).collect::<Vec<_>>(),
            ["lesson.toml"]
        );
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("huge.toml"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_finished_drawing_resolves_like_the_project() {
        let mut f = files();
        f.insert(
            "wiring/lesson.toml".into(),
            lesson("wiring", "draw", 20, "project.json", "ready")
                .replace("topics", "finished = \"finished.json\"\ntopics"),
        );
        f.insert("wiring/finished.json".into(), "{}".into());
        let c = Catalog::from_files(&f);
        assert_eq!(
            c.get("wiring").unwrap().finished.as_deref(),
            Some("wiring/finished.json")
        );
        assert_eq!(c.get("tour").unwrap().finished, None);
    }

    #[test]
    fn read_dir_reads_toml_and_json_only() {
        let dir = std::env::temp_dir().join(format!("novo-learn-{}-dir", std::process::id()));
        std::fs::create_dir_all(dir.join("a")).unwrap();
        std::fs::write(dir.join("a/lesson.toml"), "x").unwrap();
        std::fs::write(dir.join("a/project.json"), "{}").unwrap();
        std::fs::write(dir.join("a/notes.txt"), "no").unwrap();
        let (files, notes) = read_dir(&dir).unwrap();
        assert_eq!(
            files.keys().map(String::as_str).collect::<Vec<_>>(),
            ["a/lesson.toml", "a/project.json"]
        );
        assert!(notes.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn next_lesson_follows_progress_and_prerequisites() {
        use crate::progress::LessonProgress;
        let mut f = files();
        let wiring = f["wiring/lesson.toml"].replace("topics", "needs = [\"tour\"]\ntopics");
        f.insert("wiring/lesson.toml".into(), wiring);
        f.remove("lost/lesson.toml");
        let catalog = Catalog::from_files(&f);
        let done = |p: &mut Progress, id: &str| {
            p.lessons.insert(
                id.to_owned(),
                LessonProgress {
                    version: 1,
                    done: vec!["a".into()],
                    completed: Some("2026-10-16".into()),
                    unskipped: None,
                    helped: false,
                    ..Default::default()
                },
            );
        };
        let mut p = Progress::default();
        let next = |p: &Progress| catalog.next_lesson(p, false).map(|e| e.lesson.id.clone());
        assert_eq!(next(&p).as_deref(), Some("tour"));
        let wiring = &catalog.get("wiring").unwrap().lesson;
        assert_eq!(catalog.unmet_needs(&p, wiring).len(), 1);
        assert_eq!(
            catalog.track_summary(&p, "draw", false),
            TrackSummary {
                done: 0,
                total: 1,
                minutes: 0
            }
        );
        done(&mut p, "tour");
        assert_eq!(next(&p).as_deref(), Some("wiring"));
        assert!(catalog.unmet_needs(&p, wiring).is_empty());
        done(&mut p, "wiring");
        assert_eq!(next(&p), None);
        assert_eq!(catalog.track_summary(&p, "draw", false).done, 1);
    }

    #[test]
    fn a_path_lists_its_lessons_and_names_the_next_one() {
        use crate::progress::LessonProgress;
        let mut f = files();
        f.remove("lost/lesson.toml");
        f.insert(
            "paths.toml".into(),
            "[[path]]\nid = \"p\"\ntitle = \"Path\"\ntitle_nl = \"Pad\"\nlessons = [\"tour\", \"wiring\", \"later\"]\n".into(),
        );
        let catalog = Catalog::from_files(&f);
        assert!(catalog.notes.is_empty(), "{:?}", catalog.notes);
        let path = &catalog.paths[0];
        assert_eq!(path.title(Lang::Nl), "Pad");
        let ids = |drafts| -> Vec<String> {
            catalog
                .path_lessons(path, drafts)
                .map(|e| e.lesson.id.clone())
                .collect()
        };
        assert_eq!(ids(false), ["tour", "wiring"], "drafts stay out");
        assert_eq!(ids(true), ["tour", "wiring", "later"]);
        let mut p = Progress::default();
        let next = |p: &Progress| {
            catalog
                .path_next(p, path, false)
                .map(|e| e.lesson.id.clone())
        };
        assert_eq!(next(&p).as_deref(), Some("tour"));
        p.lessons.insert(
            "tour".into(),
            LessonProgress {
                version: 1,
                completed: Some("2026-10-19".into()),
                unskipped: None,
                helped: false,
                ..Default::default()
            },
        );
        assert_eq!(next(&p).as_deref(), Some("wiring"));
        let sum = catalog.path_summary(&p, path, false);
        assert_eq!((sum.done, sum.total), (1, 2));
    }

    #[test]
    fn a_path_naming_a_missing_lesson_is_a_note() {
        let mut f = files();
        f.insert(
            "paths.toml".into(),
            "[[path]]\nid = \"p\"\ntitle = \"Path\"\nlessons = [\"tour\", \"nope\"]\n".into(),
        );
        let catalog = Catalog::from_files(&f);
        assert!(
            catalog
                .notes
                .iter()
                .any(|n| n.contains("unknown lesson `nope`")),
            "{:?}",
            catalog.notes
        );
    }

    #[test]
    fn practised_topics_count_completed_lessons_only() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/lessons");
        let (files, _) = read_dir(&root).expect("lessons");
        let catalog = Catalog::from_files(&files);
        let mut progress = Progress::default();
        assert!(catalog.practised_topics(&progress, false).is_empty());
        let e = catalog
            .visible(false)
            .find(|e| !e.lesson.topics.is_empty())
            .expect("a lesson with topics");
        progress.lessons.insert(
            e.lesson.id.clone(),
            crate::progress::LessonProgress {
                version: e.lesson.version,
                done: e.lesson.steps.iter().map(|s| s.id.clone()).collect(),
                completed: Some("2026-12-25".into()),
                unskipped: None,
                helped: false,
                ..Default::default()
            },
        );
        let topics = catalog.practised_topics(&progress, false);
        // Level names and course codes are not skills.
        let skills = e.lesson.topics.iter().filter(|t| !catalog.is_filing(t));
        assert_eq!(topics.len(), skills.count());
        assert!(topics.iter().all(|(_, n)| *n == 1));
        for filing in ["lead", "Tin", "lea-105", "alu305"] {
            assert!(catalog.is_filing(filing), "{filing}");
        }
        for skill in ["live", "cables", "fault-finding", "tin plating", "kop-x"] {
            assert!(!catalog.is_filing(skill), "{skill}");
        }
    }
}
