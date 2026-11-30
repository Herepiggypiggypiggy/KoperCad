# Handoff: clipped panels

Branch `claude/project-thread-7kxuzx` (kopercad). The change is in `crates/novo-app/src/app/panel_dock.rs`
(`remember_want`, `wanted`, the `scrolls` branch of `show_docked`, `spacers` widening) plus small window edits.

Resume: `scripts/qa.sh run --only 9941` and `--only 9942` (needs xvfb, openbox, mesa-vulkan-drivers). Evidence in
`qa/pr<N>-<sha8>/`.

Traps: egui grows a Ui's max_rect when one widget is wider, so one long header or fixed-width field widened the
whole window; keep long summaries as their own wrapping line. `is_disabled` in lesson_verify_cables now picks the
lowest control with a label.

Macro follow-up: `MacroLibrary::install_once` (novo-parts `macros/starter.rs`) holds the once-per-name ledger; a user who wants a
starter back imports it again. `part_picker::picker_ui` keeps a minimum list height and scrolls to itself on open. Palette:
`best_greyed` in `novo-workflow/src/palette.rs` keeps a lesson below a greyed command that matches at least as well, unless the
query asks for a lesson. Scenarios 9944 (macro panes) and 9945 (Cables picker).
