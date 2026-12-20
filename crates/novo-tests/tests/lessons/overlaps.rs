//! Wires of a lesson project must not run over each other (the `wire.overlap` check draws a warning
//! triangle on them). None does today.

use novo_core::Project;

use super::common::lessons_dir;

/// `<lesson>/<file>`: how many overlapping wire pairs a file may have (none today).
const KNOWN: &[(&str, usize)] = &[];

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

/// Every wire of a lesson project runs on the grid in straight, horizontal or vertical stretches.
#[test]
fn lesson_wires_are_never_slanted() {
    let mut bad = Vec::new();
    let mut dirs: Vec<_> = std::fs::read_dir(lessons_dir())
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    for dir in dirs {
        for file in ["project.json", "finished.json"] {
            let Ok(text) = std::fs::read_to_string(dir.join(file)) else {
                continue;
            };
            let project = Project::from_json(&text).expect("the file loads");
            for w in project.wires() {
                let Some(pts) = novo_editor::geometry::wire_points(&project, w.id) else {
                    continue;
                };
                if pts
                    .windows(2)
                    .any(|s| (s[0].x - s[1].x).abs() > 1e-6 && (s[0].y - s[1].y).abs() > 1e-6)
                {
                    bad.push(format!(
                        "{}/{file}: wire {:?} is slanted: {pts:?}",
                        dir.file_name().unwrap().to_string_lossy(),
                        w.id
                    ));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
