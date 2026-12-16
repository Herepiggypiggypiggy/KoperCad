# HANDOFF: ALU-309 Drives and motors (2026-12-16)

State: five lessons `ready`, claims backed, walks pass at 1366x768 and 1920x1080, lint, quality strict and the replay gates pass. Written from the generator pattern below; nothing in the lessons quotes a norm (rule W37): numbers come from the pump-station motor and the window's own estimate, backed by `crates/novo-app/src/app/lesson/claims_alu309_tests.rs` (listed in assets/lessons/claims.toml).

Where the learner finds it: Learn window, All lessons, Aluminium chip, programme Aluminium, course ALU-309 Drives and motors (path alu-309).

Traps found while writing:
- Simulate > Motor at variable frequency docks in the right pane stack at both sizes; its table needs a scroll in the pane and the Region column is cut at 1366 (hint added; app finding: the table has no horizontal room there). The generated walk closes the window after the open step, so the window steps are walked by 4355-4358 which keep it open, scroll at fixed pane points and click the number fields by the label rect read with `tree` (the Learn card height moves the pane, so recalibrate when a step text changes length).
- Smooth scrolling needs `wait 30` after a pane `scroll` before a click, or the click lands on another row (it selected everything once).
- The window toggles: a lesson started with it open would close it on the open step; the how line says to close it first.
- Starting method in the Inspector is a text field (dol, star-delta, soft, drive), far down the Calculation inputs; the Calculations window covers the drawing, so the lesson tells the learner to close it first. Real typing works (walk 4359).
- Table values print rounded ("29.09 A", "63", "0.80"): the claims compare the printed form. Set `supply.short_circuit_ka` is not scriptable by a solve op, so no weak-supply lesson yet (on this 10 kA supply every method passes).
- `touch crates/novo-app/build.rs` before a walk build; qa.sh builds the controllers add-on (wasm) first, call `kopercad-cli qa run --only alu309 --out DIR` directly instead.
Regenerate generated walks with `kopercad-cli lesson qa <id> --number <n>` after a text change; the real-input walks are hand-kept (the coordinates were read from `tree`).
