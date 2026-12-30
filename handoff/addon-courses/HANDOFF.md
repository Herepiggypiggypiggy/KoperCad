# Add-on courses: handoff

- Format and pilot outline: `docs/learning/ADDON-COURSES.md`. A course is the first path of the kit's lesson pack (`paths.toml`); no path shows "Course in preparation".
- App: `crates/novo-app/src/app/learn/suite/addons.rs` (cards, `KITS`), drawings `crates/novo-theme/src/addon_art.rs`, colours `metals::addon`, words `addon_name_<id>` in `ui.toml`.
- Scenarios 27665 (both sizes), 27666 (wheel, 1366) and 27667 (Interface size 150%, 1366).
- Owner's choices: cards styled like the level cards, four per row, the whole page scrolls, own drawn icons with a fine line, gray with "Not installed yet".
- Controllers has no known owner thread: find one or write its course in this lane.
