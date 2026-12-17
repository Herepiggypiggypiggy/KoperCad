# Handoff: lesson files per folder

Why: every lesson PR appended to `claims.toml`, `baseline.txt`, `quality-baseline.txt`, `paths.toml`, `programmes.toml` and `lesson/mod.rs`, so each merge made every other open lesson PR conflict.

What exists: see `docs/learning/PIPELINE.md` section 4a (table of where each thing lives, rebase recipe for old PRs). Code: `novo-learn` `catalog.rs` (builds paths, programmes, capstone and self-check lists from the lessons), `scorecard.rs` (`Claims::from_dir`, `read_baseline`, `write_baseline`), `quality.rs` (`read_baseline_dir`, `write_baseline_dir`), `novo-app/build.rs` (`lesson_test_mods`). Tests: `crates/novo-learn/tests/parallel_lessons.rs`, `repo_lessons.rs`.

Traps: a hand-copied key list in `crates/novo-tests/tests/lessons/common.rs` (`LESSON_KEYS`) must get any new lesson.toml key. `lesson baseline --update` rewrites only changed files; commit only your lessons' ones. Lesson ids `paths` and `programmes` are reserved (folders of the same names hold paths and programmes).
