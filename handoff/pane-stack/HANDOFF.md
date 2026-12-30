# Pane stack handoff

Code: crates/novo-app/src/app/panel_dock.rs (`pin_rule_keep`, `stack_layout`, dump markers `pinned ok fits/CUT`, `pinned SHORT`, ` covered`), learn/focus.rs (step -> pane), learn/mod.rs `reset_workspace_for_lesson` (clean start; test `every_window_group_of_the_workbench_is_reset_at_lesson_start` scans Workbench for window groups).
Rules: card_first when the step works in no other pane or the pane is not open; a form the step works in keeps FORM_USABLE (180) up to FORM_NEED_CAP; other panes beside it fold to their header while the card wants more.
Tools: scripts/card-sweep.sh plays the generated lesson walks at 1366x768 with a card guard after every step (chunks with --skip/--limit; about 30 s per lesson). The disk is shared: clean /tmp/qa-*, /tmp/sw-*, target/debug/incremental; touch crates/novo-app/build.rs after a disk-full build.
Existing layout machinery: layout_presets/ (slots per workspace and size class), window2/layout.rs (placements, reset), view.reset_panels command. Check these before adding anything.
