# Lesson lane P3: visual capture per step

Scope (docs/learning/PIPELINE.md section 9): `kopercad-cli lesson qa <id>` writes a QA scenario that
walks a lesson by real input at both sizes, a shot per step, `check_layout` at the end.

Done
- Generator `crates/novo-cli/src/commands/lesson_qa.rs` and the CLI command `lesson qa`.
- QA steps `click_pin`, `drag_pin`, `click_device` (`crates/novo-cli/src/qa/steps.rs`); scene dump has `pin_names`.
- Walks 4001 to 4005 for five Start-here lessons (placing-parts, wiring-modes, tags-and-pages, time-savers, potentials), green at 1366x768 and 1920x1080.
- Test: generated walks in the repo are current.

Next (in order)
1. Real input for the ops still listed as gaps (counts over all 67 lessons): Cabinet edits 10 plus Place all 4, cable 4, contact image 3, type_text 2, wire select 2, issue revision 2, tee 2, rename 2, list_row 2. Done in follow-up 2 (this PR): live badge clicks (`click_live`, pushbuttons held) and page jumps (`go_page`). Done in follow-up 1: held key (cause was the dropped `phase` argument in `testuser.rs`) and `ui_click` (`click_anchor`).
2. Walk the other Lead lessons (numbers 4006 to 4099) as the rewrite lanes land them; a rewritten lesson regenerates its walk.
3. Reading steps that carry a gesture only in `how` (right-click Show where it goes) get a `solve` in the lesson so the walk can do them.

Open questions
- FINDING (live-view lesson, maybe more): the live view starts at the engine's rest state (`novo_sim::rest_state`: breakers on, normally-closed contacts closed), but the lesson says every switch is open and its steps 3 and 5 are already satisfied when a person arrives (the headless replay starts from all open, so its gate passes). The walk for live-view was not committed for that reason; walks for the live lessons wait for the rewrite lane to fix the text or the start state.
- Esc does not close the Keyboard shortcuts pane while its filter has the keyboard (time-savers step 4 text says it does): lesson text or app behaviour, for the lesson rewrite lane.
