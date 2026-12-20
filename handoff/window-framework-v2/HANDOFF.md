# Window framework v2: handoff

Branch: claude/project-thread-yvmaaj (kopercad). PR: see PROGRESS.md.
State: window2 module merged-ready, not called by the app yet (no UI entry; `#![allow(dead_code)]` until the first caller).
Resume: `CARGO_TARGET_DIR=/home/user/target cargo test -p novo-app window2`; then `scripts/fmt.sh`, clippy.
Shared interface with T1 (UI kit, novo-theme): only `header::show(ui, title, icon, help, actions, closable)`. Do not stack PRs.
Traps: egui tests must call `out.textures_delta.clear()`; edge-touching rects count as intersecting in egui, rules use strict overlap.

Update 2026-12-05: #2475 merged. Inspector PR wires window2::rules::{avoid_selection,keep_on_screen} into panel.rs (not for flyouts, which must stay at the edge: the Issues flyout moved aside and broke the design-checks lesson), publishes the selection rect from inspector.rs, docks the Inspector by default. Next: visible scroll cue for docked forms (fill_above scroll areas; request from the UI kit thread), layout memory wiring, centre class.
