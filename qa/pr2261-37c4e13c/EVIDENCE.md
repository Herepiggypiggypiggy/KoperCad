# Evidence for PR #2261 (a panel docking no longer zooms the drawing)

Code head: 37c4e13cc3450ec4c2942edab4ee5c44cbb930b3. Pictures: /mnt/project-files/qa/pr2261-37c4e13c/ (main's in main/), not committed.

- Where the user finds it: Schematic, place a symbol, open Preferences (Ctrl+K, Preferences) or any docked panel. Zoom and drawing stay as they were (SCH-024).
- Cause: `panel_dock::take_changed` asked for a fit of the drawing on every dock change; with a symbol on the page that fit is a close fit (57% to 159%).
- report.md ("source at git 37c4e13c"): 21601 (1366x768) and 21602 (1920x1080) pass with check_layout.
- Guard: both fail on clean main 2e61ee41 (baseline-main-2e61ee41/report-new-scenarios-and-1106.md): `Zoom 57%` / `Zoom 85%` is gone after Preferences opens.
- Regression: report-dock-family.md is the dock family on this change (11xx dock, fold and pane scenarios and 20160, 49 runs, both sizes): 48 pass; 1106-save-changes-minimum-1920 fails the same way on clean main (same baseline file), so it is not from this change. That run used the same tree before it was committed (its report names the parent commit 2e61ee41 as the source).
- Tests: novo-canvas unit test `a_drawing_that_grew_after_the_fit_is_not_refitted_when_a_panel_opens`; novo-canvas and novo-app suites pass; clippy -D warnings clean on both.
