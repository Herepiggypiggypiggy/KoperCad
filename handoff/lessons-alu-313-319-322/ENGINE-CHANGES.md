# Engine changes made by the ALU-313 writer (novo-learn, crates/novo-learn/src/check.rs), 2026-12-15
Two new state checks so a lesson can tick honestly on issuing a revision and on locking a page:
- `expect = { revisions = N }` holds when the project has at least N issued revisions.
- `expect = { page_locked = "Main circuit" }` holds when that page (name or title) is locked with a revision.
Other ALU lanes (319, 322) may use them; do not add a second copy. Test: `cargo test -p novo-learn revision_and_page`.
Command `revision.issue` as a check ticks when the window OPENS, so never use it to mean "issued".

## Added when closing the gaps (variants, finished drawings, import walk)

- Checks `expect = { option = "retrofit" }` (the project defines that option id), `{ option_on = "retrofit" }` (a yes/no option is on in the current choice), `{ variants = 2 }` (at least that many saved variants) and `{ conditioned = "-M1" }` (the device has a condition, so it appears only with some choice). They read the project properties `kc.options`, `kc.variants`, `kc.option.<id>` and `kc.when` that `novo-workflow::options` writes; `novo-learn` has no dependency on `novo-workflow`.
- Solve op `{ options = { define = "Retrofit" } }`, `{ options = { tie = { device = "-M1", option = "retrofit", on = true } } }`, `{ options = { set = { option = "retrofit", on = true } } }` and `{ options = { save = "As found" } }`: the same functions as the buttons of the Project options and variants window.
- Lesson key `drawing = false`: the lesson reads, checks or writes documents and leaves the drawing as it was, so the scorecard column `finished` says `n/a` (alu-313-import-ways, alu-319-technical-file, alu-322-read-the-plant, alu-322-template-start). The other 13 lessons have a `finished.json` written from their own solve.
- `finished.json` is generated, not drawn: `WRITE_LESSON_FINISHED=<id>[,<id>] cargo test -p novo-app --lib write_lesson_finished` replays the solve and saves the project it leaves (for the macro lesson it also drops the macro with a click on the sheet). Add `WRITE_LESSON_FINISHED_PROBE=1` to print whether the drawing changed at all (a lesson that did not change it gets `drawing = false` instead).
- New lesson alu-313-two-states (variants for a cut-over) with a claims test and the walks 31307 (1366) and 31317 (1920). The walk found that the Inspector squeezes the Project options pane at the side once a device is selected, so the lesson tells the learner to float the window.
- Walk 31306 drives the four Import centre tiles with real files through `answer_dialog` (the native dialog is answered by the control harness): DXF background report, spreadsheet review and apply, EPLAN report of what was carried and left out, part table mapping.
