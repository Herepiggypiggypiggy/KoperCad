# Roadmap: multi-section cabinet lineup in 3D

Scope: show every section of a multi-section cabinet (`[[section]]`, `+CAB1..N`, see `handoff/example-sections/`) side by side in 3D and as a front elevation, fast on large sites.

Done
- Lineup engine `novo_scene3d::build::lineup` (sections on one floor, fronts in one plane, own door and hinge per section, busbar link bars through the joints with risers for steps) and `model::lineup(project, with_wires)`.
- 3D view switch Lineup (command `view.3d_lineup`, 3D rail > Layers): read-only view, Door slider opens the doors of the sections holding the selection (all when nothing selected).
- Front elevation DXF `novo_interop::elevation` (command `export.lineup_dxf`): body, door, joints, tags, widths, overall width and height.
- Tests: unit tests in both modules, `crates/novo-tests/tests/lineup_site.rs` (Site cabinet, 7 sections), QA 26270 (3D), 26271 (DXF export).

Next
- Per-section door angle limits (the slider uses the limit of the cabinet the 3D view was opened on).
- Doors with devices on them in the elevation; section selection by click that opens the section in the Cabinet.
- Wires between sections (cross-plate wires are not routed today, see example-sections handoff).
- Plinth, lifting eyes, joints with real section-to-section gap from the enclosure series.

Open questions
- Should a lineup have its own page in the drawing set (PDF) next to the DXF?
