# Handoff: Tin PLC lessons

Base project `@example:plc-cabinet` (cards -A2 DI16, -A3 DQ8, -A4 AI4). QA numbers 29500-29502 (TIN-205), 29510-29514 (TIN-206). Claims tests: `crates/novo-app/src/app/lesson/claims_tin205_tests.rs` (also replays plc-panel, plc-io and the eight lessons).

App changes the lessons need: PLC program window gained a "Mixing line" button, anchors `plc.example`, `plc.mixing`, `plc.run`, `plc.text`, and the signal `plc_program_run` (ticks after a successful Run).

Traps:
- Typed programs: the replay and QA walk start from an empty box (no Ctrl+A in replay); a learner presses Ctrl+A first.
- Predict steps need `pause = true` or the card skips the "why".
- `lit` takes a pin (`-H1:X1`); NC contacts use `pole_closed`. Only pushbuttons are momentary; -B5 is a latching sensor (click once).
- `[hold]` quality rule treats every -B tag as a push button (false positive, worded around).
- At 1366x768 the Learn + Live + PLC program stack hides Run: the lessons tell the learner to Float the Learn card; walks click "Float this panel".
- Walks are hand-edited (typing, held presses, page jumps); header says "Walk written from", so the generator staleness test skips them. The done-card `expect` ends each walk (the card is gone after the last Next).
- plc-io was flipped from early to ready (replay passes; NOTES.md gaps remain).
- Findings for others: dock stack crowding at 1366; plc-cabinet page 5 overlapping wire labels (example, not this lane).
