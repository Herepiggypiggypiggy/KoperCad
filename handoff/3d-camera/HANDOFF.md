# 3D camera and showcase: handoff
- Camera maths: `crates/novo-view3d/src/camera.rs` (`MIN_DISTANCE` 2 mm, `near()`, `looking_from`).
- Lenses: `LENSES` in `crates/novo-app/src/settings.rs` (Preferences > 3D > Lens): Telephoto 12, Narrow 20, Normal 35, Wide 50, Ultra wide 75 degrees.
- Toggle: `ViewOption::FlagMarkers`, command `view.3d_flag_markers`, row "Warning triangles" in the 3D Layers flyout.
- QA: `qa/scenarios/24350-3d-camera-closeup-and-warning-toggle.qa`. Evidence lives on the mount, not in the repo.
