//! A lesson step that says "press Q, type X, press Enter" must find the part it then places as
//! the first part in the list (the learner presses Enter on the first row). Walk 2 of 2026-12-17
//! found `main` ranking a receiver's dry contact above the contactor's main contacts.

use novo_symbols::Library;
use novo_workflow::commands::Context;
use novo_workflow::keymap::Keymap;
use novo_workflow::palette::{Kind, Mode, Palette, Sources, Target};

fn first_part(query: &str) -> Option<String> {
    let library = Library::builtin().unwrap();
    let keymap = Keymap::workflow();
    let sources = Sources {
        project: None,
        library: Some(&library),
        keymap: &keymap,
        context: Context {
            has_project: true,
            has_page: true,
            ..Context::default()
        },
        lessons: &[],
        macros: &[],
        addons: &[],
    };
    Palette::default()
        .search_in(Mode::Place, query, &sources)
        .into_iter()
        .find(|r| r.kind == Kind::Symbol)
        .and_then(|r| match r.target {
            Target::Symbol(id) => Some(id),
            _ => None,
        })
}

#[test]
fn the_first_part_for_main_is_the_contactor_main_contacts() {
    assert_eq!(
        first_part("main").as_deref(),
        Some("iec/contactors/main_3p")
    );
}

#[test]
fn every_type_and_enter_step_places_the_first_result() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/lessons");
    let mut checked = 0;
    let mut wrong = Vec::new();
    for entry in std::fs::read_dir(root).unwrap().flatten() {
        let Ok(text) = std::fs::read_to_string(entry.path().join("lesson.toml")) else {
            continue;
        };
        let doc: toml::Table = toml::from_str(&text).unwrap();
        for step in doc
            .get("step")
            .and_then(|s| s.as_array())
            .into_iter()
            .flatten()
        {
            let Some(demo) = step.get("demo").and_then(|d| d.as_array()) else {
                continue;
            };
            let placed_by_expect = step
                .get("expect")
                .and_then(|e| e.get("device"))
                .and_then(|d| d.get("symbol"))
                .and_then(|s| s.as_str());
            for (i, item) in demo.iter().enumerate() {
                let Some(typed) = item.get("type").and_then(|t| t.as_str()) else {
                    continue;
                };
                let enter = demo
                    .get(i + 1)
                    .is_some_and(|n| n.get("key").and_then(|k| k.as_str()) == Some("Enter"));
                let after_place = i > 0
                    && demo[i - 1].get("press").and_then(|p| p.as_str()) == Some("tool.place");
                if !enter || !after_place {
                    continue;
                }
                let ghost = demo[i + 1..].iter().find_map(|n| {
                    n.get("ghost")
                        .and_then(|g| g.get("symbol"))
                        .and_then(|s| s.as_str())
                });
                let Some(expected) = ghost.or(placed_by_expect) else {
                    continue;
                };
                // `no K1` names a device of the project: the list then offers "of a device".
                if typed
                    .split_whitespace()
                    .last()
                    .is_some_and(|w| w.len() > 1 && w.starts_with(char::is_uppercase))
                {
                    continue;
                }
                checked += 1;
                let got = first_part(typed);
                if got.as_deref() != Some(expected) {
                    wrong.push(format!(
                        "{}: type `{typed}` gives {got:?}, the step places {expected}",
                        entry.file_name().to_string_lossy()
                    ));
                }
            }
        }
    }
    assert!(checked >= 4, "only {checked} steps checked");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
