# Handoff: grid dots high-DPI
Branch claude/project-thread-d8kqbl. Cause: grid_mesh drew sheet dots 1 device pixel (major 2), so 0.5 pt at 200%.
Fix: crates/novo-canvas/src/grid.rs dot_width_pt (1.2 pt minor, 2 pt major, whole device pixels). Scene dump key `grid_dots` reports what was drawn.
Guard: qa/scenarios/21501..21503 (WINIT_X11_SCALE_FACTOR 1.5, 2, 3). Fails with the old rule (verified).
Other hairlines (lines style, snap marker, selection) already use screen points and scale; 3D view has its own renderer.
Evidence: /mnt/project-files/qa/pr<N>-<sha8>/.
