# 3D settings and ground grid: handoff
Branch `claude/project-thread-ajnbq7`, one PR. Code: `crates/novo-app/src/app/{view3d_ground,view3d_prefs,preferences_3d}.rs`, `settings.rs` (`View3dPrefs`), `novo-view3d/src/dimension.rs` (`LengthUnit`, `dimensions_in`).
- Quality, lens, unit, edges and labels act at once; layers at start and first view act on the first 3D frame only (a preference never undoes a manual Layers switch).
- Unit changes the text of Dimensions, Measure readout and drag gaps; typed boxes, wire and heat texts stay mm.
- Ground grid is overlay data (floor = bounds.min.y), colour from `palette.ground_grid` (lightened in this PR), default on.
- Evidence in the PR under `qa/pr-3dset-297a9205/` (project mount was full). Scenarios 2910, 2911.
