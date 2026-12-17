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

Follow-up (after #2721)
- `SectionExtent::door_max_deg` (each door stops at its own limit) and `SectionExtent::origin` (plate point + origin = lineup world position).
- Wires between sections: `model::transit_wires` draws `novo_routing::model::Routed::transits` (the wiring engine's side-wall routes; no second router). Raw ids from `1 << 50`; wires of one pair of sections lie in lanes.
- `crates/novo-pdf/src/lineup.rs`: A3 sheet of the elevation at a standard scale; command `export.lineup_pdf` (Export menu, "Lineup front as PDF"). The elevation data comes from `novo_interop::elevation::sections` (doors devices included).
- Double-click a section in the lineup: `View3dMode::open_section`, consumed at the start of the next frame (Lineup switched off, Cabinet on that section).
- Left: no QA scenario for the double click (no display on the cloud box); heat/airflow across sections; section-level picking highlight.
