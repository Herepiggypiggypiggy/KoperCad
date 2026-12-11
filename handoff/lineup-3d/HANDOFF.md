# Handoff: lineup 3D

Branch `claude/project-thread-joitpk` (repo kopercad), based on main after #2664 (multi-section examples).

Files
- `crates/novo-scene3d/src/build/lineup.rs`: `assemble(Vec<SectionScene>) -> Lineup` (scene + `SectionExtent`s). Section `i` has `ItemId(Door/Enclosure/Plate, i)`, hinge `door_group(i)` = `1 + 100 i` (section 0 keeps `DOOR_HINGE`). Raw ids that clash between sections are moved up by `i << 40`. Link bars have raw ids from `1 << 48`.
- `crates/novo-scene3d/src/build/model.rs`: `sections(project)` (natural order of tags), `lineup(project, with_wires)`.
- `crates/novo-app/src/app/view3d/`: `Controls::lineup`, `ViewOption::Lineup`, `scene_job` builds the lineup scene when `Request::lineup`; `mod.rs` turns off single-enclosure overlays (surface panes, pins, heat tint, vents, wire runs, dimensions, dragging) while `built_lineup`.
- `crates/novo-view3d/src/door.rs`: hinge side is read from the door's own middle, not the frame width.
- `crates/novo-interop/src/elevation.rs` and `export_lineup_dxf` in `app/wire/production.rs`.
- Command tables: `view.3d_lineup`, `export.lineup_dxf` (commands, homes, menus, rail, presentation, nl aliases, command-table snapshot).

Traps
- A lineup is read-only; edits are done in a section's own view (switch Lineup off).
- Sections of different depth are lined up by the front of their doors, so a busbar can step in depth; the link has a riser.
- Different section heights stand on one floor, so a bar at the same height from the top of the plate is at different world heights; the link steps.
- `cargo test -p novo-tests --test lineup_site` builds the whole app: ~8 min cold. Use one `CARGO_TARGET_DIR`.
