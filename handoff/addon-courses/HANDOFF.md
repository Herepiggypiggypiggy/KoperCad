# Add-on courses: handoff

- Format and pilot outline: `docs/learning/ADDON-COURSES.md`. A course is the first path of the kit's lesson pack (`paths.toml`); no path shows "Course in preparation".
- App: `crates/novo-app/src/app/learn/suite/addons.rs` (cards, `KITS`), drawings `crates/novo-theme/src/addon_art.rs`, colours `metals::addon`, words `addon_name_<id>` in `ui.toml`.
- Scenarios 27665 (both sizes), 27666 (wheel, 1366) and 27667 (Interface size 150%, both sizes). Painted cards, tiles and drawings are pinned by `*.golden` files (`KOPERCAD_UPDATE_GOLDEN=1` to rewrite).
- Owner's choices: cards styled like the level cards, four per row, the whole page scrolls, own drawn icons with a fine line, gray with "Not installed yet".
- Controllers has no known owner thread: find one or write its course in this lane.

## Conveyor course, lessons 1 to 4

- `addons/conveyor-kit/pack/data/lessons/conveyor-{read-a-line,motor-feeders,sensors,supply-and-24v}`, path in `paths.toml`, quoted numbers in `crates/novo-examples/tests/claims_conveyor_course.rs`.
- Walked by hand, every step with a picture: `handoff/addon-courses/WALK-conveyor-1-4.md`. A scripted walk does not count.
- Next: lessons 5 (wires, terminals, cables) and 6 (cabinet). Read the report, drawer and cabinet code first.
