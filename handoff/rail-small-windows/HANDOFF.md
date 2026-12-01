# Rail small windows: handoff

Branch `claude/project-thread-khpj2z`, one PR from main. Cause: the foot height was estimated 3 to
7 pt too small and the foot was drawn bottom-up over the scrolling zones, so the lowest rows (3D
statistics, 3D hints, Terminals, Cables) sat under Expand at 900x600.

Fix (`crates/novo-app/src/app/rail.rs`): `split()` gives the foot its exact height
(`foot_height`) and the zones the rest; both are child uis with fixed rects. A 16 pt fade shows
hidden rows above or below. Rail frame margin is 6 x 4 (was 6 x 6) so the schematic rail at 1366x768
(content 560 of 561 pt) still needs no scrolling.

Test: `rail_tests::every_workspace_rail_keeps_its_foot_apart_from_the_scrolling_zones`.
QA: `scripts/qa.sh --only rail-short-window` (20900 at 1366/1920, 20901 at 900x600).

Trap: check_layout reports S4 "may overlap" at 900x600 for rows scrolled under the foot; same on
clean main, pictures are fine.
