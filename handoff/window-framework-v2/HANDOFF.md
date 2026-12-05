# Window framework v2: handoff

Branch: claude/project-thread-yvmaaj (kopercad). PR: see PROGRESS.md.
State: window2 module merged-ready, not called by the app yet (no UI entry; `#![allow(dead_code)]` until the first caller).
Resume: `CARGO_TARGET_DIR=/home/user/target cargo test -p novo-app window2`; then `scripts/fmt.sh`, clippy.
Shared interface with T1 (UI kit, novo-theme): only `header::show(ui, title, icon, help, actions, closable)`. Do not stack PRs.
Traps: egui tests must call `out.textures_delta.clear()`; edge-touching rects count as intersecting in egui, rules use strict overlap.
