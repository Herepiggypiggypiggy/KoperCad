# 3D camera and showcase: handoff
- Camera maths: `crates/novo-view3d/src/camera.rs` (`MIN_DISTANCE` 2 mm, `near()`, `looking_from`).
- Lenses: `LENSES` in `crates/novo-app/src/settings.rs` (Preferences > 3D > Lens): Telephoto 12, Narrow 20, Normal 35, Wide 50, Ultra wide 75 degrees.
- Toggle: `ViewOption::FlagMarkers`, command `view.3d_flag_markers`, row "Warning triangles" in the 3D Layers flyout.
- QA: `qa/scenarios/24350-3d-camera-closeup-and-warning-toggle.qa`. Evidence lives on the mount, not in the repo.
- Showcase: `qa/fixtures/showcase-airflow-cabinet.novo` is generated from `cabinet-cooling-advice.novo` by a Python script that rewrites the device and placement records (gaps of 12 mm keep clear of the 10 mm "too close" mark). Scenario `qa/scenarios/24351-showcase-airflow-hero.qa` adds the fan and grille, runs Quick heat, hides triangles and tag labels, folds panels and takes 84 frames. Run it with `KOPERCAD_MOTION=1 KOPERCAD_FIXED_CLOCK=30` (see `docs/testing/qa-suite.md`, "Capturing an animation"), at 2560x1440; crop 2168x1220 at +50+195, scale to 1920x1080, cross-fade the last 10 frames into the first 10 for a loop, encode with ffmpeg `libwebp_anim -q:v 90`.
- Camera and panel clicks in the scenario depend on toolbar height; if the toolbar changes, re-measure the fold clicks and framing.
