2026-11-30 16:25 UTC thread started from feature-test results (SCH/WIR A reports).
2026-11-30 17:20 UTC all fixes coded with tests; clippy clean; crate tests running.

## 2026-11-30 (evening)
- Merged main (after #2027, #2006, #2018); fmt, clippy -D warnings clean; tests for novo-editor, novo-terminals, novo-app pass; full workspace passed on the previous merge.
- Source head 7ecb7b5; evidence in qa/pr2023-7ecb7b55/ (2823, 2824 at 1366x768 and 1920x1080, check_layout ok, baseline vs clean main in CHECKS.md). PR head is the evidence commit on top (QA files only).
- Open: strip Up/Down "stops after once" not reproduced headless.

## 2026-12-01
- PR 3: numbering mode rows always on screen (9941 fixed; 24 and 25 updated, wires are numbered on placement), open-end triangle per cap, motor-phase refusal, typed-value limits, Autopilot and Preferences fit, Tab for wire proposals (egui moved focus before the editor read the key), rail Accept all test. Source head c22577bd; evidence qa/pr-wiring-pr3-c22577bd/.
- Next: proposals vanishing silently, strip Up/Down feedback, E-23, terminal items, PE-bridge picture in a fresh project, then P-R-B after #2041.
- PR 5 (source 1626a019, evidence qa/pr-wiring-pr5-1626a019/): hostile duct size refused in rules; scenarios 55, 56, 34, 38, 2423, 7374 were stale (moved UI) and are fixed; Ctrl+3/4/5 now open the drawers in the Cabinet workspace (real bug, scenario 2460); "Checking..." pill no longer stuck in quiet lessons (real bug, scenario 2461); jumper bar drawn for every strip style (disconnect, fused, PE, N).
- Next PR: terminal Inspector (per-terminal part/symbol override, same-name join rule), label collisions in tight strips, PE-bridge picture in a fresh project.
- #2062 merged. Owner nits carried to the next PR: picture of a fused or PE strip with the jumper bar drawn, 1920x1080 pictures for 2460 and 2461, picture of the 200 mm duct refusal. Observation: bridging terminals 5 and 7 ("Bridged, skipping terminal 6") draws no bar because the run gap is 20 mm (STRIP_RUN_GAP); decide whether a skip should still draw the bar. A scenario that boxes two neighbouring terminals on the page, sets fuse and connects them did not select them (the drawer ticks do not select page terminals), so that picture is not done yet.
