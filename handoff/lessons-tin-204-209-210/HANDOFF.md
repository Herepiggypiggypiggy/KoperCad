# Handoff: Tin 204 / 209 / 210 lessons

Branch `claude/project-thread-56ih1q` of kopercad. Not merged yet; see the PR for the head SHA.

## State
- 13 lessons, ids in `assets/lessons/paths.toml` (tin-204, tin-209, tin-210) and `programmes.toml` (`path =` on the three courses).
- Hot-box heat lessons (cooling-selection, cooling-advice, cooling-what-if, cooler-layout, simulate-3d) use the sealed cooling fixture `cooling-advice/project.json` (also used by `kitting`; `crates/novo-tests/tests/lessons/cooling.rs` checks it). heat-and-sizing, the EMC lessons and editing/build-order use `@example:` bases.
- App changes: `open_gallery_example`, anchors `heat.selection.add` and `emc.check.show_plate`, and the Cabinet Heat panel now reads the openings stored in the project (it ignored them until the 3D view had been drawn).
- Claims: `crates/novo-app/src/app/lesson/claims_tin_tests.rs`, listed in `assets/lessons/claims.toml`.
- Norms: no norm-derived statement is used in these lessons (W37 list is empty).

## Resume
- Build: `CARGO_TARGET_DIR=/tmp/tgt cargo build -p novo-app -p novo-cli`. After ANY lesson edit run `touch crates/novo-app/build.rs` and rebuild, or the app refuses the lessons ("not the ones in assets/lessons").
- Walks: `kopercad-cli lesson qa <id> --number N --out DIR`, then replace "NOT BY REAL INPUT" steps with real clicks (`click_anchor`), `KOPERCAD_BIN_DIR=/tmp/tgt/debug kopercad-cli qa run DIR --size 1366x768 --out OUT`.
- After adding anchors: `UPDATE_LESSON_REGISTRY=1 cargo test -p novo-app --lib the_lesson_registry_file_is_current`.

## Traps
- Heat result buttons (Cooling advice, Cooler layout, What-if) are hidden while a run goes; with Auto on a cancelled run restarts. Walks untick Auto then press Cancel. Debug Thorough runs take minutes.
- Vents added by lessons persist in user settings outside the project, so a second walk starts with the fan already in.
- Lessons that open examples rely on PR 2688 (worker-thread example opening, W15) for correct behaviour in the real app.

## Findings to route (walk 1366/1920)
- FIXED: Cooling advice now has a pinned footer button "Add the best pair" (anchor `heat.advice.add`) and the Cooler layout "Apply the moves" row sits above the scroll area; walks click both by anchor at 1366 and 1920.
- Learn card text is clipped at 1366 while Heat panels stack: the pane-stack thread has a local fix in `panel_dock.rs` `pin_rule` (card reserves its content height); it uses 29422/29424 as its repro. Not in this PR.
- 1920: Heat panel rows cut off by the window edge (S3 from check_layout).
- Bonding chip n/a in all shipped examples (no plate finish/bonding data).
- EMC banner Apply was clipped under the Learn card at 1366 (moved the step to the schematic card).
- Heat panel at 1366: the Add button of the Cooling selection is half clipped at the bottom of the panel.
- Example emc page 3: Autopilot proposal tooltip overlaps wires at the default view.
