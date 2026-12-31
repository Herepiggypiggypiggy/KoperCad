//! No loose lessons: every shipped lesson, the add-on lesson packs included, is in a course
//! or is a capstone or self-check of a level. A retired lesson is not offered, so it needs none.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use novo_learn::catalog::{self, Catalog, Files};
use novo_learn::{Pack, Status, pack};

/// Add-on lessons written before their kit had a course. This list only shrinks: give the pack
/// a path in its `paths.toml` and take the lesson out here. Never add a new lesson to it.
const AWAITING_AN_ADDON_COURSE: [&str; 3] = [
    "conveyor-safety-set-coverage",
    "crane-drive-hoist-tour",
    "crane-safety-set-coverage",
];

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(dir: &Path) -> Files {
    let (files, notes) = catalog::read_dir(dir).expect("the lessons folder is readable");
    assert!(
        notes.is_empty(),
        "{}: files skipped: {notes:?}",
        dir.display()
    );
    files
}

/// The lesson pack of every add-on in the repository that has one.
fn addon_packs() -> Vec<Pack> {
    let mut packs: Vec<Pack> = std::fs::read_dir(repo().join("addons"))
        .expect("addons/ is readable")
        .filter_map(|entry| {
            let entry = entry.expect("addons/ entry");
            let lessons = entry.path().join("pack/data/lessons");
            if !lessons.join(pack::PACK_FILE).is_file() {
                return None;
            }
            let id = entry.file_name().to_string_lossy().into_owned();
            Some(Pack {
                addon_name: id.clone(),
                addon_id: id,
                files: read(&lessons),
            })
        })
        .collect();
    packs.sort_by(|a, b| a.addon_id.cmp(&b.addon_id));
    packs
}

#[test]
fn every_lesson_is_in_a_course() {
    let mut files = read(&repo().join("assets/lessons"));
    let core = Catalog::from_files(&files);
    let (reports, notes) = pack::merge(&mut files, &addon_packs());
    assert!(notes.is_empty(), "add-on lesson packs: {notes:#?}");
    assert!(!reports.is_empty(), "no add-on lesson pack was read");
    let all = Catalog::from_files(&files);
    assert!(all.rejected.is_empty(), "{:?}", all.rejected);
    assert!(all.notes.is_empty(), "{:#?}", all.notes);

    // A course is a level's course, or a reading path an add-on brings with its lessons.
    // A core reading path that no level names (draftsperson, panel-builder...) is not one.
    let core_paths: BTreeSet<&str> = core.paths.iter().map(|p| p.id.as_str()).collect();
    let mut courses: BTreeSet<&str> = all
        .programmes
        .iter()
        .flat_map(|p| p.courses.iter().filter_map(|c| c.path.as_deref()))
        .collect();
    courses.extend(
        all.paths
            .iter()
            .map(|p| p.id.as_str())
            .filter(|id| !core_paths.contains(id)),
    );
    let in_a_course: BTreeSet<&str> = all
        .paths
        .iter()
        .filter(|p| courses.contains(p.id.as_str()))
        .flat_map(|p| p.lessons.iter().map(String::as_str))
        .collect();

    let loose: BTreeSet<&str> = all
        .entries
        .iter()
        .map(|e| &e.lesson)
        .filter(|l| l.status != Status::Retired)
        .filter(|l| !(l.kind.is_graded() && l.programme.is_some()))
        .map(|l| l.id.as_str())
        .filter(|id| !in_a_course.contains(id))
        .collect();

    let waiting: BTreeSet<&str> = AWAITING_AN_ADDON_COURSE.into_iter().collect();
    let new: Vec<_> = loose.difference(&waiting).collect();
    assert!(
        new.is_empty(),
        "{} lesson(s) in no course: add `paths = [{{ id = \"<course path>\", order = N }}]` to \
         lesson.toml (the courses are in assets/lessons/programmes; an add-on lists its own in \
         its paths.toml): {new:#?}",
        new.len()
    );
    let placed: Vec<_> = waiting.difference(&loose).collect();
    assert!(
        placed.is_empty(),
        "take these out of AWAITING_AN_ADDON_COURSE: {placed:?}"
    );
}
