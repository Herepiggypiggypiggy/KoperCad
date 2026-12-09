# Lesson P4 handoff
Branch claude/project-thread-6fb36p. Code: crates/novo-learn/src/drift.rs, crates/novo-cli/src/commands/lesson.rs
(`drift`), crates/novo-app/src/app/learn/replay.rs (`lesson_drift`, `with_drift`).
Resume: `cargo test -p novo-learn drift; cargo test -p novo-cli --lib lesson; cargo test -p novo-app --lib a_failed_step_carries`.
Traps: select ops may name a wire `a~b`; names after the first creating step are skipped by design.
"Which example change did it" is answered as the example id plus the tags the project has instead, not a diff.
