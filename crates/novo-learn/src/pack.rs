//! Lesson packs from add-ons (add-on API 3, kind `lesson-pack`): a folder inside an add-on
//! with the layout of the lessons folder (`tracks.toml`, `paths.toml`, `glossary.toml`,
//! `<id>/lesson.toml`, `<id>/project.json`) plus `lesson-pack.toml`, which names the pack.
//!
//! A pack adds lessons, tracks, reading paths and glossary words to the files the catalog is
//! built from. It never replaces anything: a lesson id, track id, path id or glossary word the
//! program (or an earlier pack) already has makes that lesson or file refused, with a note. It
//! cannot touch programmes, the card wording (`ui.toml`) or the registry; a pack lesson is
//! linted by the pack author's own gate, not by the program's.
//!
//! Pure: the app reads the add-on folders (`novo_addons::AddonSet::content`) and hands the
//! text here.

use std::collections::BTreeSet;

use serde::Deserialize;

use crate::catalog::{Files, GlossaryFile, PathsFile, TracksFile};

/// The file that marks a folder as a lesson pack.
pub const PACK_FILE: &str = "lesson-pack.toml";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PackFile {
    pack: PackInfo,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PackInfo {
    id: String,
    title: String,
    #[serde(default)]
    summary: String,
}

/// One pack as read from an add-on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pack {
    pub addon_id: String,
    pub addon_name: String,
    /// Files relative to the pack folder.
    pub files: Files,
}

/// What a pack added, for the Learn window and the add-on's Details.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PackReport {
    /// The add-on that carries the pack.
    pub addon_id: String,
    /// The learning path that is the add-on's course: the first one its `paths.toml` names.
    /// None while the pack has no path, so Learn says the course is in preparation.
    pub course: Option<String>,
    pub pack_id: String,
    pub title: String,
    pub summary: String,
    pub addon_name: String,
    /// Ids of the lessons added.
    pub lessons: Vec<String>,
}

/// Adds the packs to `files`. Returns what each pack added and one sentence per thing refused.
pub fn merge(files: &mut Files, packs: &[Pack]) -> (Vec<PackReport>, Vec<String>) {
    let mut reports = Vec::new();
    let mut notes = Vec::new();
    let mut seen_packs = BTreeSet::new();
    for pack in packs {
        let who = pack.addon_id.as_str();
        let header = match pack
            .files
            .get(PACK_FILE)
            .map(|t| toml::from_str::<PackFile>(t))
        {
            Some(Ok(h)) => h.pack,
            Some(Err(e)) => {
                notes.push(format!("{who}: {PACK_FILE}: {e}"));
                continue;
            }
            None => {
                notes.push(format!("{who}: the lesson pack has no {PACK_FILE}"));
                continue;
            }
        };
        if !seen_packs.insert(header.id.clone()) {
            notes.push(format!(
                "{who}: lesson pack `{}` is already there, left out",
                header.id
            ));
            continue;
        }
        let mut report = PackReport {
            addon_id: pack.addon_id.clone(),
            course: None,
            pack_id: header.id.clone(),
            title: header.title,
            summary: header.summary,
            addon_name: pack.addon_name.clone(),
            lessons: Vec::new(),
        };
        let mut dirs: BTreeSet<&str> = BTreeSet::new();
        for rel in pack.files.keys() {
            match rel.split_once('/') {
                Some((dir, _)) => {
                    dirs.insert(dir);
                }
                None if matches!(rel.as_str(), "tracks.toml" | "paths.toml" | "glossary.toml") => {}
                None if rel == PACK_FILE => {}
                None => notes.push(format!(
                    "{who}: {rel} is not read from a lesson pack (it cannot change {rel})"
                )),
            }
        }
        for dir in dirs {
            let has_lesson = pack.files.contains_key(&format!("{dir}/lesson.toml"));
            if has_lesson && files.contains_key(&format!("{dir}/lesson.toml")) {
                notes.push(format!(
                    "{who}: lesson `{dir}` already exists, the pack's copy is left out"
                ));
                continue;
            }
            for (rel, text) in pack
                .files
                .iter()
                .filter(|(r, _)| r.starts_with(&format!("{dir}/")))
            {
                // Another lesson's file is never overwritten, a sample project included.
                if files.contains_key(rel) {
                    notes.push(format!("{who}: {rel} already exists, left out"));
                } else {
                    files.insert(rel.clone(), text.clone());
                }
            }
            if has_lesson {
                report.lessons.push(dir.to_owned());
            }
        }
        append_tracks(files, pack, &mut notes);
        report.course = append_paths(files, pack, &mut notes);
        append_glossary(files, pack, &mut notes);
        reports.push(report);
    }
    (reports, notes)
}

fn append(files: &mut Files, name: &str, text: &str) {
    let base = files.entry(name.to_owned()).or_default();
    if !base.is_empty() && !base.ends_with('\n') {
        base.push('\n');
    }
    base.push('\n');
    base.push_str(text);
}

fn append_tracks(files: &mut Files, pack: &Pack, notes: &mut Vec<String>) {
    let Some(text) = pack.files.get("tracks.toml") else {
        return;
    };
    let who = &pack.addon_id;
    let own = match toml::from_str::<TracksFile>(text) {
        Ok(t) => t.track,
        Err(e) => return notes.push(format!("{who}: tracks.toml: {e}")),
    };
    let have: BTreeSet<String> = files
        .get("tracks.toml")
        .and_then(|t| toml::from_str::<TracksFile>(t).ok())
        .map(|t| t.track.into_iter().map(|t| t.id).collect())
        .unwrap_or_default();
    if let Some(t) = own.iter().find(|t| have.contains(&t.id)) {
        return notes.push(format!(
            "{who}: tracks.toml: track `{}` already exists, the file is left out",
            t.id
        ));
    }
    append(files, "tracks.toml", text);
}

fn append_paths(files: &mut Files, pack: &Pack, notes: &mut Vec<String>) -> Option<String> {
    let text = pack.files.get("paths.toml")?;
    let who = &pack.addon_id;
    let own = match toml::from_str::<PathsFile>(text) {
        Ok(t) => t.path,
        Err(e) => {
            notes.push(format!("{who}: paths.toml: {e}"));
            return None;
        }
    };
    let have: BTreeSet<String> = files
        .get("paths.toml")
        .and_then(|t| toml::from_str::<PathsFile>(t).ok())
        .map(|t| t.path.into_iter().map(|t| t.id).collect())
        .unwrap_or_default();
    if let Some(t) = own.iter().find(|t| have.contains(&t.id)) {
        notes.push(format!(
            "{who}: paths.toml: path `{}` already exists, the file is left out",
            t.id
        ));
        return None;
    }
    append(files, "paths.toml", text);
    own.into_iter()
        .find(|p| !p.lessons.is_empty())
        .map(|p| p.id)
}

fn append_glossary(files: &mut Files, pack: &Pack, notes: &mut Vec<String>) {
    let Some(text) = pack.files.get("glossary.toml") else {
        return;
    };
    let who = &pack.addon_id;
    let own = match toml::from_str::<GlossaryFile>(text) {
        Ok(t) => t.term,
        Err(e) => return notes.push(format!("{who}: glossary.toml: {e}")),
    };
    let have: BTreeSet<String> = files
        .get("glossary.toml")
        .and_then(|t| toml::from_str::<GlossaryFile>(t).ok())
        .map(|t| t.term.into_keys().collect())
        .unwrap_or_default();
    if let Some(k) = own.keys().find(|k| have.contains(*k)) {
        return notes.push(format!(
            "{who}: glossary.toml: word `{k}` already exists, the file is left out"
        ));
    }
    append(files, "glossary.toml", text);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;

    fn lesson(id: &str, track: &str) -> String {
        format!(
            "format = 1\nid = \"{id}\"\nversion = 1\nstatus = \"early\"\ntitle = \"{id}\"\nexplain = \"e\"\nsummary = \"s\"\ntrack = \"{track}\"\norder = 1\nlevel = \"beginner\"\nminutes = 5\nproject = \"@blank\"\n\n[[step]]\nid = \"one\"\ntitle = \"One\"\ntext = \"Read this.\"\nexpect = {{ live = true }}\nsolve = [ {{ command = \"sim.live\" }} ]\n"
        )
    }

    fn pack(addon: &str, entries: &[(&str, String)]) -> Pack {
        Pack {
            addon_id: addon.into(),
            addon_name: "Kit".into(),
            files: entries
                .iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        }
    }

    const HEADER: &str = "[pack]\nid = \"crane\"\ntitle = \"Crane lessons\"\n";

    #[test]
    fn a_pack_adds_lessons_a_track_and_words() {
        let mut files = Files::new();
        files.insert(
            "tracks.toml".into(),
            "[[track]]\nid = \"core\"\ntitle = \"Core\"\n".into(),
        );
        files.insert("glossary.toml".into(), "[term.a]\ntext = \"A\"\n".into());
        let p = pack(
            "crane-kit",
            &[
                (PACK_FILE, HEADER.into()),
                (
                    "tracks.toml",
                    "[[track]]\nid = \"machines\"\ntitle = \"Machines\"\n".into(),
                ),
                ("glossary.toml", "[term.fem]\ntext = \"A class\"\n".into()),
                ("hoist/lesson.toml", lesson("hoist", "machines")),
            ],
        );
        let (reports, notes) = merge(&mut files, &[p]);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(reports[0].lessons, ["hoist"]);
        let catalog = Catalog::from_files(&files);
        assert!(catalog.notes.is_empty(), "{:?}", catalog.notes);
        assert!(catalog.get("hoist").is_some());
        assert_eq!(catalog.tracks.len(), 2);
        assert!(catalog.glossary.contains_key("fem") && catalog.glossary.contains_key("a"));
    }

    #[test]
    fn the_first_path_of_a_pack_is_its_course() {
        let header = (PACK_FILE, HEADER.to_owned());
        let hoist = ("hoist/lesson.toml", lesson("hoist", "machines"));
        let paths = (
            "paths.toml",
            "[[path]]\nid = \"crane-course\"\ntitle = \"Cranes\"\nlessons = [\"hoist\"]\n".into(),
        );
        let with = pack("crane-kit", &[header.clone(), hoist.clone(), paths]);
        let (reports, notes) = merge(&mut Files::new(), &[with]);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(reports[0].addon_id, "crane-kit");
        assert_eq!(reports[0].course.as_deref(), Some("crane-course"));
        let without = pack("crane-kit", &[header, hoist]);
        let (reports, _) = merge(&mut Files::new(), &[without]);
        assert_eq!(reports[0].course, None);
    }

    #[test]
    fn a_pack_never_replaces_what_is_there() {
        let mut files = Files::new();
        files.insert("starter/lesson.toml".into(), lesson("starter", "core"));
        files.insert(
            "tracks.toml".into(),
            "[[track]]\nid = \"core\"\ntitle = \"Core\"\n".into(),
        );
        let p = pack(
            "crane-kit",
            &[
                (PACK_FILE, HEADER.into()),
                (
                    "tracks.toml",
                    "[[track]]\nid = \"core\"\ntitle = \"Mine\"\n".into(),
                ),
                ("starter/lesson.toml", lesson("starter", "core")),
                ("programmes.toml", "x = 1".into()),
                ("hoist/lesson.toml", lesson("hoist", "core")),
            ],
        );
        let (reports, notes) = merge(&mut files, &[p]);
        assert_eq!(reports[0].lessons, ["hoist"]);
        assert_eq!(notes.len(), 3, "{notes:?}");
        assert_eq!(files["tracks.toml"].matches("[[track]]").count(), 1);
        assert!(files["starter/lesson.toml"].contains("title = \"starter\""));
    }

    #[test]
    fn a_pack_without_its_header_or_twice_is_refused() {
        let mut files = Files::new();
        let (reports, notes) = merge(
            &mut files,
            &[
                pack("a", &[("x/lesson.toml", lesson("x", "t"))]),
                pack(
                    "b",
                    &[
                        (PACK_FILE, HEADER.into()),
                        ("y/lesson.toml", lesson("y", "t")),
                    ],
                ),
                pack(
                    "c",
                    &[
                        (PACK_FILE, HEADER.into()),
                        ("z/lesson.toml", lesson("z", "t")),
                    ],
                ),
            ],
        );
        assert_eq!(reports.len(), 1);
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert!(files.contains_key("y/lesson.toml") && !files.contains_key("z/lesson.toml"));
    }
}
