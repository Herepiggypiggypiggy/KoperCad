//! No text of a drawing that a lesson ships over another text, a wire, a symbol or the frame, and
//! no supply arrow on the frame line. And on a laptop screen, where small text is enlarged to stay
//! readable, only what `ON_SCREEN` lists still lies over a line.
//!
//! See the findings with `cargo run -p novo-tests --example example_texts -- -v --lessons [ID]`
//! and `... -v --screen ID`.

use novo_core::Document;
use novo_tests::example_texts::{WINDOWS, check_project, lesson_projects, on_screen};

fn repo() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Findings still open per lesson project; every other one has none. The counts may only go down.
const OPEN: &[(&str, usize)] = &[];

#[test]
fn every_project_a_lesson_ships_reads_clean() {
    let projects = lesson_projects(&repo());
    assert!(projects.len() > 90, "found {} projects", projects.len());
    let mut wrong = Vec::new();
    for (name, project) in projects {
        let found = check_project(&project);
        let open = OPEN.iter().find(|(o, _)| *o == name).map_or(0, |(_, n)| *n);
        if found.lines.len() != open {
            wrong.push(format!(
                "{name}: {} findings, {open} listed as open (lower the list when it shrinks):\n  {}",
                found.lines.len(),
                found.lines.join("\n  ")
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Texts that lie over a line with the whole page on screen: at 1366x768 and at 1920x1080. The
/// numbers may only go down.
const ON_SCREEN: &[(&str, [usize; 2])] = &[
    ("motor-starter", [1, 0]),
    ("motor-starter-live", [0, 0]),
    ("estop-machine", [0, 0]),
    ("roller-door", [5, 0]),
];

#[test]
fn enlarged_text_keeps_off_the_lines_on_a_small_screen() {
    let all = novo_examples::registry::all_examples(&repo());
    let mut wrong = Vec::new();
    for (id, most) in ON_SCREEN {
        let spec = all.iter().find(|s| s.id == *id).expect("a shipped example");
        let mut doc = Document::default();
        (spec.build)(&mut doc).expect("builds");
        for ((window, size), most) in WINDOWS.into_iter().zip(most) {
            let found = on_screen(doc.project(), size);
            if !found.astray.is_empty() {
                wrong.push(format!(
                    "{id} at {window}:\n  {}",
                    found.astray.join("\n  ")
                ));
            }
            if found.over.len() != *most {
                wrong.push(format!(
                    "{id} at {window}: {} texts over a line, {most} listed (lower the list when it \
                     shrinks):\n  {}",
                    found.over.len(),
                    found.over.join("\n  ")
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
