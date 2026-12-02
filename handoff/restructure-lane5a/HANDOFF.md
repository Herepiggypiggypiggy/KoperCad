# Handoff: restructure lane 5a (novo-canvas model.rs split)

Branch `claude/project-thread-vr7ag3` (repo kopercad), one PR, from main 8465815.

State: split done and proven (G1 fmt + clippy -D warnings clean; G2 `cargo test --workspace` 8,987 passed / 0 failed / 61 ignored before and after, every suite line identical; G3 pub item list identical). G4 QA subset evidence is on the mount under `qa/pr<N>-<sha8>/`.

Files: `mod.rs` (docs, imports, `mod` list, `pub use`, test-only helpers), `style` (conversions, SymbolArt, ModelStyle, ModelLayers), `glyphs`, `sheet` (frame, title block, revisions, underlay), `notes` (symbol notes, tag and note placement), `scene` (PageScene, rebuild, apply, sync_symbol), `hit` (wire parts, double click, wire looks), `labels` (label hits, text records, drawn tags), `wires`, `strips` (bridge bars, strip heads), `demo`, `tests`.

Only edit beyond moving: private items used across the new files became `pub(super)`; `use super::*;` in each child; `strips` and `wires` are imported with a private `use` (they have no pub items). `cargo fmt` re-wrapped the dedented tests.

Traps: `scripts/check-windows-imports.sh` takes a built Windows folder or zip, so it does not apply to a source-only move. After READY do not push; follow-ups are a new PR from main.
