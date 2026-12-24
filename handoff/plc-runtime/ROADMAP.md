# PLC runtime (lane 1 of the PLC kit: T17, T18, T19)

Plan: `handoff/kits/plc-kit-plan.md` (project mount), sections S1-S3 and the 2026-12-23 lane addendum.

Scope: the simulated PLC that runs programs against the drawing and against plant models.

## Found on 2026-12-23 (already on main)
- `novo_sim::program`: Structured Text and a ladder notation, `Runtime` (one scan), `Bench` and `ClosedLoop` (wired to the drawing), the PLC program window (`app/plc/run.rs`). Input override from a controller panel exists, so T0 is covered for digital inputs.

## Done
- T17 scan engine: `novo_sim::program::Controller` (CPU modes, scan time model, jitter, watchdog, cold and warm restart with RETAIN, forces, trends, breakpoints, step, record and replay, reaction latency).

- T19 window on the Controller (local commit, waits for 3228 to merge): CPU lamp, stop, warm and cold start, scan-cycle view, force table, trend, breakpoints, replay; QA scenario `qa/scenarios/3300-plc-cpu-strip-scan-cycle.qa`.
- T18: user FUNCTION_BLOCK and FUNCTION (compiled by inlining per instance), ARRAY, Instruction List (`IL ... END_IL`, forward jumps only), text FBD netlist (`FBD ... END_FBD`, data-flow order). Tests `program_pous.rs`, `program_il.rs`, `program_fbd.rs`.

## Next, in order
1. After 3228 merges: push T19 and T18 as PRs from main (they sit on commits 3fcd351 and f9c9653 onward).
2. Language still missing: TYPE/STRUCT, STRING, VAR_IN_OUT, arrays of blocks, SFC/GRAFCET (T26), PLCopen XML read (T27).
3. Handover: `Controller::handover_findings` is shown in the window; a project-level check cannot see live forces, so the export/handover step still needs to read it.
3. Analog I/O in the image (word addresses exist; scaling stays at the card, T8).
4. Hand the T23 test bench the replay and coverage hooks.

## Open questions
- Runtime in a wasm sandbox (plan S1) or in process with watchdog limits (today)? In process is what runs; a wasm host kind is only needed for add-on supplied engines.
