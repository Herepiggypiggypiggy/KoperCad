# Handoff: lessons TIN-211/212

Branch claude/tin-211-212-lessons from main 334c5bd. Files: assets/lessons/tin-fault-*, tin-doc-*, paths.toml (tin-211, tin-212), programmes.toml (path on TIN-211/212 only), baseline.txt.
Generator scripts were scratch (not kept); edit the lesson.toml files directly.

Design: fault lessons are on `@example` (Gate 1 motor starter, tags -S0 -S1 -K1 -F1 -F2 -M1). They differ from the LEA-108 fault-* lessons: learner injects (inject), follows voltage with Why (potentials), different causes (tripped -F2, welded -S1:13, one welded pole -K1:3, phase L3 lost before the fuses). Doc lessons use commands and a typed edit with a `manual` reason.

Norm statements (W37): none. No lesson cites a standard, clause, limit, colour or marking letter.

Traps: push buttons need a held press (W4/W30, expects add not pole_closed). Typed steps are `manual`. QA numbers 29600-29699.

Open (honest state, nothing here is READY yet):
- Generated walks 29600-29610 use click_device, which does not select in the live view (the click lands on a pin or nothing); fault walks need a click on the tag label instead. Typed steps (description edit) are not walked by real input.
- App issues seen: status chip reads DEFECT INJECTED while a lesson hides the fault (W32); at 1366x768 the Defects card is squeezed under Learn, Live potentials and Inspector so Repair is cut off (pane stack PR 2886 area).
- Not run: cargo test -p novo-cli lesson (disk), 1920x1080 full re-walk of the fault lessons.
