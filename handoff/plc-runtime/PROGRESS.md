2026-12-23 09:50 UTC T17 engine (Controller) written with 16 tests; PR to follow
2026-12-23 10:00 UTC PR 3228 (T17 engine) opened; Main A READY at a060be8b; formatting-only fix 4b71ca94 pushed at the coordinator's request
2026-12-23 11:00 UTC T19 window on the Controller built locally (commit 3fcd351), QA scenario 3300 passes at both sizes; held until 3228 merges (READY PRs get no more pushes, one allowed branch)
2026-12-23 12:00 UTC T18 user FUNCTION_BLOCK/FUNCTION/ARRAY, IL and text FBD built locally with tests; held with T19

## 2026-12-24 bundle 2: T23, T26, T27 (this PR)
- T23 test bench with coverage: `novo_sim::program::{Suite, SuiteReport, Coverage}`; window section "Test bench" (Example script, Run tests, Copy report). Scenarios 3310a/b.
- T26 SFC/GRAFCET text (`SFC ... END_SFC`, lowered to ST in `parser/sfc.rs`); window "Sequence" section and the Sequence example button. Scenario 3311.
- T27 PLCopen XML (`novo_sim::program::plcopen`): read ST and ladder units, write a program; window menu PLCopen.
- A new lesson anchor `plc.sequence` (registered in learn/mod.rs, labels.rs, docs/design/lesson-anchors.md). An unregistered anchor crashed the window: register every anchor.
- Not built: FBD/IL/SFC bodies in PLCopen (listed as skipped), writing user blocks to PLCopen, design checks of the bench (stay core), HMI mock and alarms (T25), bus timing (T24).

## 2026-12-24 bundle 3: T25 alarm model and HMI mock (branch claude/plc-t24-t25, stacked on PR 3501)
- Engine `novo_sim::program::alarms`: `HmiConfig::parse` (ALARM, PANEL, BUTTON, LAMP, NUMERIC lines), `AlarmEngine` (class, on-delay, group, LATCH; states unacknowledged, acknowledged, returned-unacknowledged; first-out per group within 1 s; diagnostics buffer of 500). 5 integration tests and 2 unit tests.
- Window: app/plc/hmi_ui.rs, section "Operator panel and alarms"; buttons hold their input address while pressed. Scenario 3312.
- Not built: T24 bus timing (needs the fieldbus parts of T7), alarm history file, numeric entry fields on the panel.
- T24 bus timing (same branch): `novo_sim::program::bus` (BUS/DEVICE script, Modbus RTU, PROFIBUS DP, CANopen, AS-i, EtherCAT, PROFINET RT; estimate; findings against the scan period) and window section "Bus timing" (app/plc/bus_ui.rs), scenario 3313. Input is its own script now; next: read the stored topology (`novo_examples::lineup::Topology::read`, from the PLC family thread, in progress) instead.

## 2026-12-24 bundle 4: language gaps (branch claude/plc-lang-gaps, stacked on 3544)
- STRUCT types: `TYPE n : STRUCT f : INT := 1; END_STRUCT END_TYPE`, elementary fields, variables `p.x` also inside user blocks (per instance). `Runtime::value_of/number("p.x")` now find them. Tests program_struct.rs.
- Still missing: enumerations, nested structs, STRING, VAR_IN_OUT, backward IL jumps.
- 12-24 later, same branch (PR 3550, "the rest of the PLC language"): enumerations (`TYPE m : (a, b := 5)` as DINT constants, also CASE labels), `VAR_IN_OUT` for function blocks (copy in before the body, copy out after; must be given in the call), IL jump back = loop (`WHILE` with the scan watchdog; one jump back per label), STRING (inline, 32 bytes, `Value` stays Copy; 80 bytes made `Value` big enough to overflow the 1 MiB-stack nesting test), test bench `EXPECT msg = 'text'`. Window: Language example button, scenario 3319.
- Still missing: nested structures, arrays of blocks and structures, numbers to text (INT_TO_STRING), pointers.

## 2026-12-24 night stack (merge order; all stacked, drafts above 3550)
3501 -> 3544 -> 3550 -> claude/plc-check (3593, scenario 3320) -> claude/plc-xref (cross-reference, scenario 3321) -> ...
3501 -> 3544 -> 3550 -> claude/plc-check (3593, scenario 3320) -> claude/plc-xref (3620, cross-reference, scenario 3321) -> claude/plc-blocklib (3643, standard blocks, scenario 3322) -> claude/plc-nested (3690, nested structs and arrays) -> claude/plc-plcopen-write (3695, PLCopen export of blocks and types) -> claude/plc-record (3723, program values in the signal recorder, scenario 3323) -> claude/plc-panels (3747, operator panel widgets, scenario 3324) -> claude/plc-online (3762, watch table writes and filter, trend CSV, scenario 3325) -> claude/plc-onlinechange (3772, Apply changes keeps state, scenario 3326) -> claude/plc-snapshots (3894, state snapshots, scenario 3327) -> claude/plc-profile (3912, line profile, scenario 3328) -> claude/plc-why (3927, Why? for a variable, scenario 3329) -> claude/plc-goto (3931, Go to line from findings and Why?, scenario 3330) -> claude/plc-skeleton (From drawing program skeleton, scenario 3331) -> ...
3501 -> 3544 -> 3550 -> claude/plc-check (3593, scenario 3320) -> claude/plc-xref (3620, cross-reference, scenario 3321) -> claude/plc-blocklib (3643, standard blocks, scenario 3322) -> claude/plc-nested (3690, nested structs and arrays) -> claude/plc-plcopen-write (3695, PLCopen export of blocks and types) -> claude/plc-record (program values in the signal recorder, scenario 3323) -> ...
3501 -> 3544 -> 3550 -> claude/plc-check (3593, scenario 3320) -> claude/plc-xref (3620, cross-reference, scenario 3321) -> claude/plc-blocklib (3643, standard blocks, scenario 3322) -> claude/plc-nested (3690, nested structs and arrays) -> claude/plc-plcopen-write (3695, PLCopen export of blocks and types) -> claude/plc-record (3723, program values in the signal recorder, scenario 3323) -> claude/plc-panels (operator panel widgets, scenario 3324) -> ...
