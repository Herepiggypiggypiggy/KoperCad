# Restructure: novo-scene3d crate

Scope: finding 2.3 of `handoff/codebase-map/RESTRUCTURE-PLAN.md`. Split the scene model out of novo-view3d so novo-interop (and any headless tool) no longer links the view crate. Pure move: no behaviour change, identical test counts.

- Step 1 (one PR): new crate `novo-scene3d` holds appearance, build/, device_shape, dimension, drag_plane, math, mesh, palette, scene. novo-view3d re-exports each module, so every `novo_view3d::<module>` path keeps working.
- Later (optional): point novo-interop at novo-scene3d directly and drop its novo-view3d dependency (needs a call from the coordinator; kept out of step 1 to stay a pure move). Register novo-scene3d in `[workspace.dependencies]` and the CLAUDE.md crate table (coordinator's small PR, rule in CLAUDE.md).
