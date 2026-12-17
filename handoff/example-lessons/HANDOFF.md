# Handoff: example lessons and docs
Branch claude/project-thread-ociyyj. Change: `ProjectRef::Gallery` in novo-learn (lesson.rs validation, catalog.rs, lint.rs skips project checks), app opener in `crates/novo-app/src/app/learn/mod.rs` (`open_lesson_project`), lesson `assets/lessons/read-an-example`, paths.toml draftsperson path.
Resume: `cargo test -p novo-learn`, `cargo test -p novo-app every_shipped_lesson_replays_alone`.
Trap: a new spec-built example needs its id added in the match in `open_lesson_project`.
