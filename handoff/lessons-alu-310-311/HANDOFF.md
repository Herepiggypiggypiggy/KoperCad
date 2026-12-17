# Handoff: ALU-310 and ALU-311

Lessons: assets/lessons/alu-31*/lesson.toml, paths `alu-310` and `alu-311` in paths.toml, programmes.toml lines on the two courses. Claims: crates/novo-app/src/app/lesson/claims_alu_tests.rs plus assets/lessons/claims.toml. QA scenarios 31100, 31101, 31110-31113 (real-input walks, both sizes).

Engine and app changes shared with others (small):
- novo-learn check kinds `emc = { rule, at_most }` and `openings = { at_least, at_most }` (Facts: emc, emc_measured, openings).
- `@example:<id>` now opens emc, ventilation-unit, pump-station and motor-control-centre.
- New anchors: emc.plate.classes/keepclear/hotspots/exposure, emc.hotspot.worst, assembly.design.temperature, assembly.heat.keep. The EMC panel scrolls to the worst-hot-spot row and the what-if buttons when a step points there; the Assembly window opens its Design tab for the two assembly anchors.

Traps: shipped examples are already cooled (ventilation-unit has a grille and a fan), so heat lessons cannot start from "hot and uncooled". Run `UPDATE_LESSON_REGISTRY=1 UPDATE_ANCHORS_DOC=1 cargo test -p novo-app --lib -- anchors_doc the_lesson_registry_file_is_current` after any anchor change; expect merge conflicts in registry.json and baseline.txt with other lanes. A new anchor label must not equal text that another lesson writes plainly (simulate-3d writes "Hot spots").
Known gaps: scorecard `finished` column is missing for all (W23: lessons do not change the drawing). The example_drawings and novo-tests suites were not run locally (disk), the drawings are untouched; CI covers them.
