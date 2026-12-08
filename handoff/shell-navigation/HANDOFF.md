# Shell and navigation: handoff

Branch claude/nav-pr2-17966763274777 (repo kopercad), from main after #2524 merged (force push of the old branch was refused). PR 2 in review, see PROGRESS.md.

Code: crates/novo-workflow/src/{menus.rs (MOVED), homes.rs (ia_map, invariant tests)}, crates/novo-app/src/app/{rail/schematic.rs HISTORY, top_bar/mod.rs undo anchors}.
Regenerate the map: `UPDATE_IA_MAP=1 cargo test -p novo-workflow the_map_document_is_current`.
Resume: `cargo test -p novo-workflow`, `cargo test -p novo-app --lib` (about 3 minutes after a 9 minute cold build), `cargo clippy -p novo-workflow -p novo-app --all-targets -- -D warnings`, `scripts/fmt.sh`.

Decisions: a command may keep a menu row beside another home only if it is in the allowlist in homes.rs (schematic drawing tools, undo, redo, print preview, add page): the row names the key. Undo and redo anchors dock.undo/dock.redo now come from the top bar.
Traps: a moved id must also lose its PLACEMENTS entry (menus test). Menu ceilings in menu_bar.rs are upper bounds and were not lowered; lower them to the exact sum in a later PR.
