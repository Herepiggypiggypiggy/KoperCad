# Restructure: novo-wiring (handoff)
State: first PR (branch claude/restructure-novo-wiring) holds the whole move. Files moved with `git mv`, so history follows.
- novo-wiring depends on novo-core, novo-symbols, novo-terminals only. novo-editor keeps tool, art, view, tests/ and examples, and `pub use novo_wiring::{...}` for every moved module, so `novo_editor::edit::place` is unchanged.
- novo-plc now depends on novo-wiring (no novo-editor, egui, wgpu or canvas in its tree).
- Tests: novo-editor 271 -> 229, novo-wiring 42, novo-plc 88; sum 359 as before. Headless (no default features) 222 as before.
- novo-wiring was not on the crate list; the PR adds its workspace.dependencies line and its CLAUDE.md row (the coordinator asked for the crate).
- Evidence: /mnt/project-files/qa/ (folder named in PROGRESS.md).
- Traps: disk fills fast; use CARGO_PROFILE_DEV_DEBUG=0 and remove the target dir after a full-workspace build.
