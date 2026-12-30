//! The stored sample projects of the productivity lessons are what their generator writes. A
//! drawing fixed by hand in the JSON is otherwise lost the next time the generator runs.

#[allow(dead_code)]
#[path = "../../examples/lesson_projects.rs"]
mod generator;

fn parsed(json: &str) -> serde_json::Value {
    serde_json::from_str(json).expect("the project is JSON")
}

#[test]
fn lesson_sample_projects_are_what_the_generator_writes() {
    let projects = generator::projects();
    assert!(!projects.is_empty());
    let stale: Vec<String> = projects
        .iter()
        .filter(|(path, json)| {
            let stored = std::fs::read_to_string(path).expect("the stored project");
            parsed(&stored) != parsed(json)
        })
        .map(|(path, _)| path.display().to_string())
        .collect();
    assert!(
        stale.is_empty(),
        "these differ from `cargo run -p novo-tests --example lesson_projects`: change the \
         generator, then run it\n{}",
        stale.join("\n")
    );
}
