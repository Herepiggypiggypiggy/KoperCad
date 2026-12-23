# PLC runtime (lane 1 of the PLC kit: T17, T18, T19)

Plan: `handoff/kits/plc-kit-plan.md` (project mount), sections S1-S3 and the 2026-12-23 lane addendum.

Scope: the simulated PLC that runs programs against the drawing and against plant models.

## Found on 2026-12-23 (already on main)
- `novo_sim::program`: Structured Text and a ladder notation, `Runtime` (one scan), `Bench` and `ClosedLoop` (wired to the drawing), the PLC program window (`app/plc/run.rs`). Input override from a controller panel exists, so T0 is covered for digital inputs.

## Done
- T17 scan engine: `novo_sim::program::Controller` (CPU modes, scan time model, jitter, watchdog, cold and warm restart with RETAIN, forces, trends, breakpoints, step, record and replay, reaction latency).

## Next, in order
1. T19 UI: put the program window on `Controller` (mode buttons, force table with lock marker, watch table, trend plot, scan-cycle view, breakpoints, step, record and replay); handover finding "forces active".
2. T18 language: user FUNCTION and FUNCTION_BLOCK, arrays, structures, strings; then FBD; then IL; known-case tests from IEC 61131-3 examples. Vendor instructions are listed as unsupported.
3. Analog I/O in the image (word addresses exist; scaling stays at the card, T8).
4. Hand the T23 test bench the replay and coverage hooks.

## Open questions
- Runtime in a wasm sandbox (plan S1) or in process with watchdog limits (today)? In process is what runs; a wasm host kind is only needed for add-on supplied engines.
