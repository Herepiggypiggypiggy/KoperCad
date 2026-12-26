2026-12-17 11:00 UTC thread started from coordinator note (H2, SO-01/02, M6, SO-05; then SO-13, SO-14, SO-17, diagonal cores added)
2026-12-17 13:00 UTC fixes written, guard tests added, goldens rewritten; running suites

## 2026-12-24 drawing audit

List in DRAWING-AUDIT.md (pictures on the project mount). H1 and H3 fixed: an interruption name with
more than four partners prints its neighbours only, and a contact table takes a place inside the frame
first. Next: H2, H4, H5.

Later on 2026-12-24: the other open rows of DRAWING-AUDIT.md in one bundle. Texts over something in the 23
non-crane examples went from 463 to 2 (a cable tag that touches the terminal name L1 beside it). Traps: an
example spec refuses unknown fields, so a new field in a kit's example would stop older versions of the
program from opening it; a build started without CARGO_PROFILE_DEV_DEBUG=0 recompiles every library.

The 90 stress pages (`text_conflicts`) had one more device tag over a line after that, and one strip name under
a terminal name. A device tag now makes a last pass over its places in finer steps and with half the air, so it
stays on a line only when nothing is free (device tag over a symbol line 327 to 244); a strip name above its row
goes 0.5 mm lower where a terminal name hangs over it. The baseline is lowered to the new counts.
## 2026-12-24 R2B71-3 and R2B71-4 again (walk build 7)

Both were seen again with PR 3317 and 3324 in the build. The triangle does stand at pin 2 of -F3; the round "1" of
the callout "Start here" lay on the pin's number and its end, so it read as pin 1. Callouts looked at one box per
symbol, which every spot round a pin lies in; they now look at each text, line and warning sign.

## 2026-12-24 second bundle (branch claude/drawing-findings-2)

Rows: R2B53-6 (part texts and notes enlarged at fit zoom ran over wires), B7-53 (live badge over a part label),
R2B71-4 (the marks of "Show me how" sat on pin numbers), R2B30-3 (wires painted over the duct labels).
The canvas now plans every enlarged label per frame (`novo-canvas/src/label_plan.rs`): it moves up to 14 px off
lines and badges, wraps a long note in two, shortens a table cell with an ellipsis, and hides a note only when it
would cover two lines or more. Proposed terminals on wires side by side stand in one straight row
(`novo-terminals/src/suggest.rs`, `align_rows`); before, jumper bars between them ran slanted through names.
Lesson drawings have a guard of their own now: `lesson_drawings_clean.rs`. Count with
`cargo run -p novo-tests --example example_texts -- -v --lessons` and `-- -v --screen ID...`.
Trap: worktrees that share a target directory must not build at once, and don't edit a source while it compiles.

Also in this branch: R2B69-6 (text of a turned symbol read upside down: `Label::upright` in `transformed`), the
core of a supply in a cable diagram reads "L1" instead of the feed's pin "1", and the coil ring of the live view
stands clear of the part label. Trap: never step an f32 up to a length in a loop. On a wire of 1e8 mm the step no
longer changes the number and the list fills the memory; use `note_place::slides`.
