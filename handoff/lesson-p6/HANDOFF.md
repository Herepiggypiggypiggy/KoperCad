# P6 fault lessons: handoff

Branch `claude/project-thread-y1flzx` of Herepiggypiggypiggy/KoperCad, PR 2683 (draft until the evidence is on the mount, then ready for the even/odd reviewer per the coordinator).

Where: `crates/novo-learn/src/lesson.rs` (`FaultSpec`, `FAULT_KINDS`, `Step::plant`, `SolveOp::Fault/Repair`),
`check.rs` (`Check::Fault`, `Facts::faults`), `lint.rs`; app side `crates/novo-app/src/app/learn/{mod,solve,replay}.rs`
and `defects_card/mod.rs`; tests `learn/fault_tests.rs`; lessons `assets/lessons/fault-*`, track and path `fault-finding`.
Format docs: `assets/lessons/README.md` section "Fault-finding lessons".

Resume: `CARGO_TARGET_DIR=/tmp/tgt cargo test -p novo-learn && cargo test -p novo-app --lib -- learn::fault_tests every_shipped_lesson_replays`.
The fault lessons are generated from nothing: edit the toml files directly.

Traps
- Pushbuttons are momentary in the live view: a lit-pin check after a click sees them released. Hold the button for
  pin voltage; the symptom tests check coil state instead.
- A welded device fault without `pin` welds the auxiliary contacts too (the starter restarts itself on stop release).
  The welded-contactor lesson welds the three main poles by pin.
- A step skipped before a frame sees it still plants (`learn_plant` plants every step up to the open one, once).
- verify steps open the Control circuit page first: selecting -K1 or -F1 jumps to the main page.
- Evidence goes on the mount only (`qa/pr<N>-<sha8>/`).
- QA: scenario 26830 walks fault-start-dead by real input; scenario numbers are unique (26700 belongs to PR 2673).
- Evidence: mount qa/pr2683-<sha8>/ (head, main, main-guard, compare.txt).
