//! The app strings the Aluminium 316 lessons quote: when the program rewords one of them, the
//! lesson that tells a learner to look for it fails here.

fn has(source: &str, needles: &[&str]) {
    for needle in needles {
        assert!(
            source.contains(needle),
            "the program no longer says {needle:?}"
        );
    }
}

#[test]
fn the_addon_window_and_command_line_say_what_the_addons_lesson_quotes() {
    has(
        include_str!("../addons/mod.rs"),
        &[
            "\"No add-ons installed\"",
            "\"Install from file...\"",
            "\"Available\"",
            "\"Refresh\"",
            "\"I trust this file\"",
            "\"Data in this project\"",
            "\"Remove data\"",
        ],
    );
    has(
        include_str!("../../../../novo-cli/src/addons.rs"),
        &["Inspect {", "Verify {", "List {"],
    );
}

#[test]
fn the_ask_claude_window_says_what_the_lesson_quotes() {
    has(
        include_str!("../assistant/mod.rs"),
        &[
            "\"Claude is off\"",
            "nothing is sent",
            "\"4. Agree\"",
            "\"2. What Claude may read\"",
            "\"I have read this and agree\"",
            "\"Turn Claude on\"",
            "Turn Claude on above to start a conversation.",
        ],
    );
    has(
        include_str!("../../../../novo-ai/src/consent.rs"),
        &["Nothing from the project"],
    );
}

#[test]
fn the_import_and_export_messages_say_what_the_eplan_dxf_and_step_lessons_quote() {
    has(
        include_str!("../../../../novo-interop/src/aml/plan.rs"),
        &["Already in the project and left as they are"],
    );
    has(
        include_str!("../eplan/import.rs"),
        &["\"Not carried over\"", "\"Guessed, not exact\""],
    );
    has(include_str!("../chrome.rs"), &["more in the same folder"]);
    has(
        include_str!("../../../../novo-interop/src/step.rs"),
        &["a part's own geometry is written as its bounding box"],
    );
}
