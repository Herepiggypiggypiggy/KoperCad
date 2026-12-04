# Handoff: lane 4A-4

Branch `ws-lane4a4-workbench-split`; PR 1 is the impl split described in ROADMAP.md. See PROGRESS.md for the head SHA and review state.
Resume: `git fetch origin && git merge origin/main`, `scripts/fmt.sh`, `cargo clippy -p novo-app --all-targets -- -D warnings`, `cargo test -p novo-app`, `scripts/public-items.sh` before/after must be identical.
Traps: children of `workbench` use `pub(in crate::app)` where the old code had `pub(super)`; `tips_tests` reads `workbench/run_command.rs` as text, so keep the `match id {` block there; `APP_COMMANDS` is re-exported only for tests.
Coordinator: session_015gECXUDnyA5t5UZZCZfdAx.
