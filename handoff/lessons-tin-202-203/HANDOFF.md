# Handoff: Tin lessons TIN-202 and TIN-203

Branch `claude/project-thread-6fi1gc` (kopercad). Author KoperVonk, "Requested by KoperVonk". PR: see PROGRESS.md.

State: lesson files, paths, programme lines, baselines and claims are in. Tests run and green: `cargo test -p novo-learn`,
`cargo test -p novo-app --lib claims_bench`, `every_shipped_lesson`, the 152 learn tests. Walks 29300 to 29312 run by
`scripts/qa.sh run qa/scenarios/293xx-lesson-<id>.qa --out <fresh dir>`; evidence under the mount `qa/lessons-tin-202-203/`.

W37 (norms): none of these lessons states a standard, clause, colour code or limit from a norm. Norm-derived statements: none.
The ferrule colour sentence of workshop-pack was removed (it cited DIN 46228-4, which the project does not hold); bench-output says
the colour per size is KoperCAD's own default and makers differ.

Findings to route (not mine to fix):
1. The app itself cites DIN 46228-4: `crates/novo-app/src/app/bench/mod.rs:1189`, `crates/novo-reports/src/bench.rs:95` and `:550`. We hold no copy, so under W37 the app text should say "KoperCAD's default colours" instead.
2. `@example:<id>` opens only `roller-door` (and add-on examples) in the app (`learn/mod.rs` `open_lesson_project`). The CLI drift check builds any spec example, so lessons on pump-station and the like cannot be rebased yet.
3. Right-sizing lesson needs: anchors for the plate Width and Height fields in Plate setup, an anchor for the "Apply plate W x H mm" button of the "Plate too small" banner, and a check on the plate size (like `enclosure_depth`).
4. `lesson qa` runs every Cabinet drag and Place all as Skip, so those steps are not walked by real input.
5. The hand drilling plan of the shipped examples has only "planning rule" rows (rail and duct holes), no maker rows, so the lesson cannot show a maker-data row. Needs an example with a part carrying `drill_basis`.

Traps: lessons are embedded at build time, run `touch crates/novo-app/build.rs` before a walk build; a walk needs `apt-get install openbox mesa-vulkan-drivers libvulkan1 libxkbcommon-x11-0`;
use `CARGO_INCREMENTAL=0` and delete `target/debug/incremental` when the disk fills; `lesson qa` regenerates a scenario, a test fails on a stale one.

Walk results (1366 and 1920, screenshots viewed, evidence on the mount `qa/lessons-tin-202-203/`):
- Pass and committed as scenarios: cabinet-layout 29300, wire-routing 29302, panel-labels 29304, panel-plate-drawing 29305, workshop-pack 29307, bench-output 29308, drill-plan 29309.
- Not committed (the walk harness cannot do the step, not a lesson defect that was found): rails-and-ducts and enclosure-door-and-depth ("Plate setup" is under More at 1366, a folded item opens the menu only; typing into a drag value), cut-lengths (page jumps), work-cards and wire-it (strip "Next" next to the card "Next", save dialog), kitting (manual click step: the export button has no walkable solve, and giving it one lowers the scorecard). Reports in `not-walkable/`.
- Real finding fixed: rails-and-ducts and enclosure text now say Plate setup is under More in a narrow window. Two lesson titles lost the Ctrl+K search to a command of the same words (also an app ranking issue: a command above an exact lesson title).
- Generator changes (novo-cli lesson_qa.rs): a device click in the Cabinet is listed as not walkable; a reading step with a manual note is read with Next. Tests added.
