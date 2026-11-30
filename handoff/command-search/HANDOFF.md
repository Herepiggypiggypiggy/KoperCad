# Handoff: command search fixes

Branch `claude/project-thread-ec67zs`. See PR description for the head SHA and QA evidence folder.

- Search code: `crates/novo-workflow/src/palette.rs` (`macro_spec`, `macro_run_rows`, ranking at the end of `search_in`),
  tests in `crates/novo-workflow/tests/palette_quality.rs`.
- Greyed rows: `CommandField::refused` (crates/novo-app/src/command_field.rs), shown by `NovoApp::command_field`.
- `Target::MacroRun` runs through `begin_macro_ghost_with` (macro_actions.rs): typed values go to the parameter with
  that unit; `xN` places N copies side by side, one undo step each.
- View menu budget raised by 16 rows (80 -> 81 View, total 203) for the rail tools and Grid and snap.
- Not done: recents above the favourites in the empty Q (the code lists them after the favourites; a recent that is
  also a favourite is not repeated, by design); Export centre still needs a project.
