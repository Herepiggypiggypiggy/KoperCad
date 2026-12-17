# Handoff: lessons TIN-211/212

Branch claude/tin-211-212-lessons from main 334c5bd. Files: assets/lessons/tin-fault-*, tin-doc-*, paths.toml (tin-211, tin-212), programmes.toml (path on TIN-211/212 only), baseline.txt.
Generator scripts were scratch (not kept); edit the lesson.toml files directly.

Design: fault lessons are on `@example` (Gate 1 motor starter, tags -S0 -S1 -K1 -F1 -F2 -M1). They differ from the LEA-108 fault-* lessons: learner injects (inject), follows voltage with Why (potentials), different causes (tripped -F2, welded -S1:13, one welded pole -K1:3, phase L3 lost before the fuses). Doc lessons use commands and a typed edit with a `manual` reason.

Norm statements (W37): none. No lesson cites a standard, clause, limit, colour or marking letter.

Traps: push buttons need a held press (W4/W30, expects add not pole_closed). Typed steps are `manual`. QA numbers 29600-29699.

State 2026-12-16 (head feb32951, merged main 7bf6725e):
- Fault checks latch: verify steps use coil_on / not coil_on only (the pressed-button term made the tick vanish on release, so Next could not be clicked).
- Fault lessons ask which device via a predict step (click_device does not select in live view). Doc lessons: unlock step after issue, change step places a lamp.
- Walks 29600-29602, 29605-29610 are generated. wont-stop and welded-pole use hand walks 29620/29621 (real held Hold to press, Defects card closed by coordinate click 1095,604 because the pane stack clips the Live buttons at 1366x768); the generator's press/release for live push buttons is not real input.
- Passing: lint (only accepted already-holds warnings on repair/verify-stop), quality --strict 0 tin findings, novo-cli lesson tests 16, novo-learn 100, app every_shipped_lesson 2, walks at 1366 and 1920 (11/11).
Open:
- App issues (app-fix thread): status chip reads DEFECT INJECTED while a lesson hides the fault (W32); right pane stack clips the Live buttons and Defects Repair at 1366x768; Live card text names the missing phase.
- Not done: claims tests, finished.json for doc lessons, Dutch review.
