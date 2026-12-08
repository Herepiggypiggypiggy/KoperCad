# Shell and navigation (readiness plan T3)

Scope: information-architecture map, one home per command, truthful breadcrumb, open-project rule, palette ranking, consistent context menus, keyboard map review.

Done (all merged)
- #2524 one home per command (32 duplicate menu rows, rail Undo/Redo), generated map docs/design/information-architecture.md with a test.
- #2545 Cabinet and 3D breadcrumb name the workspace (from 900 pt), Vents and fans tooltip says it opens 3D, shorter EMC row, palette label-start rule and a fixed 20-query set.
- #2557 menu words hidden by default (app menu is the one menu); QA scenarios that click a menu word set `@env KOPERCAD_MENU_NAMES=1`; scenario 7530 covers the default.
- Already on main before this thread: per-workspace breadcrumb, cabinet-only landing (`land_on_cabinet_when_only_cabinet`), palette ranking, keymap no-conflicts test (`default_keymap_has_no_conflicts`).
- Context menus audited 2026-12-08: the schematic menu (`crates/novo-editor/src/view/menus.rs`) uses one label per command id (checked by script, no id with two labels); the terminal, checks, outline and changes menus keep their own homes (`homes::PANEL_BUTTONS`).

Open
1. New scenarios that click a menu word must carry `@env KOPERCAD_MENU_NAMES=1` (or click through the mark); INDEX conflicts recur after every merge.
2. The Cabinet/3D breadcrumb shows no workspace word under 900 pt (the switcher names it).
3. A test that fails when one command id has two labels in the context menu would keep point 'context menus' from drifting.
