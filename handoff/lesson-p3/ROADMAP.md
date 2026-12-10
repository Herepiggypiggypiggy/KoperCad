# Lesson lane P3: visual capture per step

Scope (docs/learning/PIPELINE.md section 9): `kopercad-cli lesson qa <id>` writes a QA scenario that
walks a lesson by real input at both sizes, a shot per step, `check_layout` at the end.

Done
- Generator `crates/novo-cli/src/commands/lesson_qa.rs` and the CLI command `lesson qa`.
- QA steps `click_pin`, `drag_pin`, `click_device` (`crates/novo-cli/src/qa/steps.rs`); scene dump has `pin_names`.
- Walks 4001 to 4005 for five Start-here lessons (placing-parts, wiring-modes, tags-and-pages, time-savers, potentials), green at 1366x768 and 1920x1080.
- Test: generated walks in the repo are current.

Next (in order)
1. Real input for the ops listed as gaps: a held key (the place wheel; needs the harness to keep a held key under Xvfb, egui drops it a frame later), `ui_click` (anchor to widget label), `list_row`, `rename`, `set_potential`, Cabinet ops, `tee`, `page`, `cable`.
2. Walk the other Lead lessons (numbers 4006 to 4099) as the rewrite lanes land them; a rewritten lesson regenerates its walk.
3. Reading steps that carry a gesture only in `how` (right-click Show where it goes) get a `solve` in the lesson so the walk can do them.

Open questions
- Esc does not close the Keyboard shortcuts pane while its filter has the keyboard (time-savers step 4 text says it does): lesson text or app behaviour, for the lesson rewrite lane.
