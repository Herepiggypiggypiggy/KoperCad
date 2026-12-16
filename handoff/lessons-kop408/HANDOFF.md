# KOP-408 lessons handoff

Four lessons, path `kop-408` (Learn window > Koper programme > KOP-408):
- kop408-design-for-fault-finding (12 steps, order 10)
- kop408-spares-and-obsolescence (10, order 20)
- kop408-retrofit (10, order 30)
- kop408-documentation-that-survives-the-author (8, order 40)
QA numbers 4480-4486: 4480 fault finding, 4481 spares, 4485 retrofit, 4486 documentation (all hand-written real-input walks, pass at 1366 and 1920); 4484 is a companion walk (Why answer by real click, repair); it ran in the selective gate and passed at both sizes. 4482/4483 generated walks were removed because the generator (before PR 2909) could not advance manual reading steps; the hand-written 4485/4486 cover those lessons and 4480/4481 are hand-edited, so they carry no generated header.

## Norms (W37)
None cited. No statement in these lessons rests on a standard.

## Findings fixed on the way
- Live view on: a click on a device works the circuit and does not select it, so "select -K1" never ticked. "Switch live off" now comes before "Select the device".
- Issuing a revision locks pages by default; retrofit now unlocks only the page it changes.
- Why? names open contacts, not broken wires; the why step is a manual reading step (no sim.why command, live.why is not a lint anchor).
- Parts library window covers the Learn card; the spares library step is a reading step.

## Gaps (app, not lessons)
- No project-wide obsolescence/lifecycle report (starter parts have no lifecycle data). Spares lesson says so.
- No check compares motor current with overload relay setting range. Retrofit lesson says so; claims test guards it.
- Fault lessons show the chip "DEFECT INJECTED (1)" (W10/W32 spoiler).
- At 1366 the pane stack squeezes the Defects card, Repair is out of view (PR 2886); the repair hint tells the learner to expand the card.
- lesson qa generator: manual reading steps are not advanced (needs Next) and Skip label text is stale.
- Finished-step scorecard column is "missing" for three lessons (accepted, W23).

## Gates run
lint 0 errors; quality --strict 0 findings for kop408; novo-learn, novo-cli lesson, novo-app lesson (103), every_shipped_lesson replay, claims_kop408 (2), clippy novo-app --tests all pass.
