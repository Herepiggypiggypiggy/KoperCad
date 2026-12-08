# Shell and navigation: handoff

State 2026-12-08: T3 deliverables merged (#2524, #2545, #2557). No open PR from this thread except the handoff update.

Code: crates/novo-workflow/src/{menus.rs (MOVED, ceilings), homes.rs (ia_map, one-home test), palette.rs (label-start rule)}, crates/novo-app/src/{settings.rs (MENU_NAMES_DEFAULT, KOPERCAD_MENU_NAMES), app/chrome.rs (breadcrumb), app/rail/schematic.rs (goes_to), app/top_bar}.
Resume: `cargo test -p novo-workflow`, `cargo test -p novo-app --lib`, `cargo clippy -p novo-workflow -p novo-app --all-targets -- -D warnings`, `scripts/fmt.sh`. Regenerate the map: `UPDATE_IA_MAP=1 cargo test -p novo-workflow the_map_document`; the command snapshot: `UPDATE_SNAPSHOT=1 cargo test -p novo-workflow --test command_table_snapshot`.

Traps: a moved command id must also lose its PLACEMENTS entry; a label change moves the golden hash of commands.tsv (`scripts/golden-outputs.sh`); scenarios that click a menu word need the @env line; one shared CARGO_TARGET_DIR for two worktrees mixes workspace crates (cargo clean the workspace crates between head and main builds); force pushes are refused, use a new branch.
