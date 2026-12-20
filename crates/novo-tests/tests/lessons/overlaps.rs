//! Wires of a lesson project must not run over each other (the `wire.overlap` check draws a warning
//! triangle on them). A few older projects still carry overlaps; this table may only shrink.

use novo_core::Project;

use super::common::lessons_dir;

/// `<lesson>/<file>`: how many overlapping wire pairs the file has today.
const KNOWN: &[(&str, usize)] = &[
    ("conveyor-line/project.json", 3),
    ("conveyor-line/finished.json", 3),
    ("crane-hoist/project.json", 1),
    ("crane-hoist/finished.json", 2),
    ("emc-fix-it/project.json", 1),
    ("emc-on-the-plate/project.json", 1),
    ("reversing-starter/project.json", 1),
    ("reversing-starter/finished.json", 1),
    ("star-delta-starter/project.json", 1),
    ("star-delta-starter/finished.json", 1),
];

#[test]
fn lesson_projects_have_no_new_overlapping_wires() {
    let mut worse = Vec::new();
    let mut counts = Vec::new();
    let mut dirs: Vec<_> = std::fs::read_dir(lessons_dir())
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    for dir in dirs {
        for file in ["project.json", "finished.json"] {
            let path = dir.join(file);
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let project = Project::from_json(&text).expect("the file loads");
            let n: usize = project
                .pages()
                .map(|p| novo_editor::overlap::page_overlaps(&project, p.id).len())
                .sum();
            let key = format!("{}/{file}", dir.file_name().unwrap().to_string_lossy());
            let allowed = KNOWN.iter().find(|(k, _)| *k == key).map_or(0, |(_, c)| *c);
            if n > allowed {
                worse.push(format!(
                    "{key}: {n} overlapping wire pairs, allowed {allowed}"
                ));
            }
            if n > 0 {
                counts.push(format!("(\"{key}\", {n}),"));
            }
        }
    }
    assert!(
        worse.is_empty(),
        "{}\ncurrent counts:\n{}",
        worse.join("\n"),
        counts.join("\n")
    );
}
