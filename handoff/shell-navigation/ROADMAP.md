# Shell and navigation (readiness plan T3)

Scope: information-architecture map, one home per command, truthful breadcrumb, open-project rule, palette ranking, consistent context menus, keyboard map review.

Done
- Audit 2026-12-07: breadcrumb per workspace, cabinet-only landing and palette ranking were already on main.
- PR 1: one home per command (32 menu rows removed, rail Undo/Redo removed), invariant test, generated map docs/design/information-architecture.md.

Next, in order
1. Menu words off by default (settings::MENU_NAMES_DEFAULT is still true): needs the top bar to hold the app menu alone; check the lessons and QA scenarios that click menu names.
2. Breadcrumb: show project / workspace / location in Cabinet and 3D (today it shows location / surface without the workspace word).
3. Cabinet rail button "Vents and fans" switches to 3D silently: name the destination.
4. Palette ranking: fixed query set test (exact, prefix, recent, fuzzy).
5. Context menus: one list of what each right-click offers, same order and wording.
6. Keyboard map review: no two chords for one command, none in conflict.
