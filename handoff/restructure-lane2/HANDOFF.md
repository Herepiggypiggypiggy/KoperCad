# Handoff: restructure lane 2 (crate boundaries)

State 2026-12-02: wave 1 finished. 2.4 #2228, 2.2 #2260, 2.1 #2273 merged. 2.5, 2.6, 2.7 examined and closed (findings below). 2.3 (novo-interop -> novo-view3d) waits for PR #2202 to merge.

Method: baseline test count with `cargo test -p X --all-targets -- --list | grep -c ': test$'` before and after; `cargo tree` before and after; QA subset (scenarios 01 to 08, 20, 30 at 1366x768 and 1920x1080) when novo-app is touched, evidence on the mount. One shared CARGO_TARGET_DIR; the cfd test binaries are huge (the disk filled twice), `rm -rf` the target dir and rebuild only what you need.
Branch limit: a thread may push only its own branch; after a squash merge, merge origin/main into it (no force push) and continue.

Findings
- 2.5 drawing primitives below novo-canvas: not needed. novo-pdf and novo-interop use novo-canvas with default-features=false, feature `model` only: no wgpu, egui or egui-wgpu is linked. They also use canvas::model (PageScene, ModelStyle ...) and Scene/Item, so moving primitives would not remove the crate dependency.
- 2.6 novo-plc -> novo-editor: the dependency is already headless (default-features=false: no egui, wgpu, canvas; only core, symbols, terminals, xref). plc uses draw_wire, Target, model_pins, add_page, last_schematic_page, judge. FOLLOW-UP (real fix, belongs with lane 5c): extract the editor's editing core (geometry, overlap, feed_name, naming, catalog, pages, pinkind and the non-UI part of edit.rs, about 2,000 lines) into a new crate (working name novo-wiring, coordinator adds it), with novo-editor re-exporting it so paths keep working; then novo-plc depends on that crate.
- 2.7 services facade: the glue is not copied. cli check, py problems_json and ai verify all call novo_reports::issues::open; only presentation differs. Only real duplicate: severity name mapping in three places.
