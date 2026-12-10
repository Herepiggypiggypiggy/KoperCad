# Handoff: lesson lane P1

State: built, in a PR (see PROGRESS.md for the number).

How it works
- `novo_learn::Registry` has `to_json` and `from_json`. The app builds it in `learn::build_registry`
  (commands, anchors, signals). `assets/lessons/registry.json` is the checked-in copy; test
  `the_lesson_registry_file_is_current` fails when it is stale. Refresh:
  `UPDATE_LESSON_REGISTRY=1 cargo test -p novo-app the_lesson_registry_file_is_current`.
- CLI code: `crates/novo-cli/src/commands/lesson.rs` (`lint`, `step_lines`, `preview_command`).
  Tests: `crates/novo-cli/tests/lesson_authoring.rs`; parity with the app's lint in
  `framework_tests.rs` (`the_cli_lint_finds_what_the_apps_lint_finds`).
- App flags (`crates/novo-app/src/lib.rs`): `--lesson <id>` starts the lesson on the first frame;
  `--dump-lesson-registry <file>` writes the registry and exits before any window.
- Preview reads lessons from `KOPERCAD_LESSONS` (existing folder override), so the edit wins over
  the embedded copy of the same id. The app must be built (`cargo build -p novo-app`).

Traps
- Adding a command or anchor needs a registry refresh in the same PR, else the freshness test fails.
- The CLI lint builds the motor starter itself (`novo-examples`), the app builds the same one.
