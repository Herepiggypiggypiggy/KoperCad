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
