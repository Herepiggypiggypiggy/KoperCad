# KOP-402 Fault forensics: handoff

## Standards (W37)
No lesson text here comes from a standard. No norm content (no trip curves, no RCD thresholds, no limits) is used. Everything the lessons say about a fault is what the simulator shows. 60898/61008/61009 are not held, so nothing about RCDs or breaker curves is written.

## Where things are
- Lessons: `assets/lessons/kop402-*/lesson.toml`; path `kop-402` in `paths.toml`; programme line in `programmes.toml`; claims in `claims.toml` -> `crates/novo-app/src/app/lesson/claims_kop402_tests.rs` (8 tests).
- QA walks (hand-written, real input): `qa/scenarios/4420`..`4424` at 1920, `4425`..`4429` are the 1366 copies (4425 of 4421, 4426 of 4422, 4429 of 4420, 4428 of 4424); 4420-4422 and 4424 run at 1920. The generated walks cannot hold a button, switch pages or use the Defects card.

## Simulator facts the lessons rely on (all in the claims tests)
- `contact_stuck_open -K1 pin 1`: coil holds, V1 and W1 lit, U1 dead.
- `contact_welded -K1 pin 13`: coil on at rest; stop drops it only while held (after a second or so) and it comes back in on release (seen in QA 4422, not in the headless rig).
- `earth_fault -M1:U1`: lit below the open contactor at rest, hidden when the pump runs.
- `coil_open -K1`, `conductor_open -K1:A1` and `tripped -F2` give the same lit picture.
- "Lit" means current-carrying. No RCD or thermal trip is modelled; Tripped just opens the relay.

## W38 (2026-12-16)
- Hidden-fault repair steps now say: open the drop-down list in the Defects card, pick the device (e.g. =A1+CAB-K1) and press Repair this device; at 1366 the walks float the card first (fold Learn, press the float icon at 1351,130, unfold Learn).
- kop402-earth-fault-and-nuisance-trip is back (2026-12-18, own PR from main after PR 2966, path kop-402 order 36). Design: an earth fault read from the picture (lit wires behind an open contactor, repaired by picking -M1) and a planted Tripped -F2 as a symptom (repaired by picking -F2), both W38. Not taught, by evidence: Measure resistance to PE reads open with an earth fault planted; Overload percent does not change Measure current; the starter -F2 has no rated current so its overload trip is not modelled (with one set the Protection card shows 0.04 A through it and never trips); generated walks cannot inject faults. Walks 4423 (1920) and 4427 (1366) scroll the Defects card to reach the picker.
- Lessons 1, 3 and 5 plant only device faults (-K1 pin 1, -K1 pin 13, -K1 coil). Lesson 2 injects its conductor, phase and wire faults itself on the Defects card (not hidden).
- Walks end by expecting the last step title.

## Traps for the next author
- The contactor needs about a second of frames to fall or pull in, and the headless claims rig borrows lesson `fault-start-dead` (it plants -K1:A1 after enough frames). Claims in `claims_kop402_tests.rs` therefore only assert instant facts (the picture at rest, who is lit). Anything dynamic is proved by the real-input walks, which is how the first draft of lesson 3 ("stop does not drop the coil") was found wrong and fixed.
- A `fault` check never matches a pin name typed as `-M1:U1` for a defect injected from the Defects card: use the device (`-M1`). Fixed in test-a-branch-in-sim.
- After a repair the coil stays latched, so "prove" steps need `pole_closed -S1` (the button held) to be honest.
- Wire number list on the Defects card: typing 3 also lists 13 and Enter picks 13. A hint says so.
- The Live card text can say "hums (a phase is missing)": that spoils a phase-loss guess, the motor step says so openly.
- Palette `defects` toggles the card; opening it folds the Live card. Fold and unfold with the card headers in walks.
- 1366: with Learn, Live and Defects cards open the Repair button and the predict options are pushed off screen (known pane stack issue, PR 2886). The narrow walks fold the Learn card around Repair.
- The scorecard for test-a-branch-in-sim is 87 (no "finished" column).

## Findings for the coordinator
1. Missing app feature: measurements and logs as lesson input (reports are given in the text).
2. Pane stack at 1366 clips Repair and predict options.
3. No RCD/earth-leakage trip or thermal overload model.
4. Generated QA cannot hold buttons or use the Defects card.
