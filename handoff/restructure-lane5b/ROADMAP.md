# Restructure lane 5b: novo-workflow commands and language

Scope: split `crates/novo-workflow/src/commands.rs` (4,259 lines) and `language.rs` (1,809) into per-area tables joined in order. Pure moves, no logic edits, no renames.

Done: snapshot test (`tests/command_table_snapshot.rs`, `tests/snapshots/command-table.txt`); `commands/{project,draw,edit,terminals,navigate,view,cabinet_heat,sim,help_learn,check,export}.rs`; `language/{project,draw,edit,navigate,view,check,export}.rs`.

Next: proof (G1 to G5), merge main right before READY, PR, hand to reviewer.
Open: `view.rs` (565 lines) and `export.rs` (731) are the largest slices; splitting further needs a non-contiguous order, so they stay. Follow-up PRs that add commands add them to the matching area file.
