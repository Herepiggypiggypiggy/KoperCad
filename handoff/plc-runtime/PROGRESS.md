2026-12-23 09:50 UTC T17 engine (Controller) written with 16 tests; PR to follow
2026-12-23 10:00 UTC PR 3228 (T17 engine) opened; Main A READY at a060be8b; formatting-only fix 4b71ca94 pushed at the coordinator's request
2026-12-23 11:00 UTC T19 window on the Controller built locally (commit 3fcd351), QA scenario 3300 passes at both sizes; held until 3228 merges (READY PRs get no more pushes, one allowed branch)
2026-12-23 12:00 UTC T18 user FUNCTION_BLOCK/FUNCTION/ARRAY, IL and text FBD built locally with tests; held with T19

## 2026-12-24 bundle 2 (branch claude/plc-t23-t26-t27, no PR yet)
- Done and tested in novo-sim (committed): T23 test bench + coverage (`testbench.rs`, `coverage.rs`, tests/program_testbench.rs), T26 SFC text language (`parser/sfc.rs`, tests/program_sfc.rs), T27 PLCopen XML read/write (`plcopen.rs`, tests/program_plcopen.rs).
- WIP, NOT yet compiled after the last edit: app side in `crates/novo-app/src/app/plc/bench_ui.rs` (Test bench and Sequence sections) and run.rs (PLCopen menu, bench state). Next: `cargo build -p novo-app`, fix errors, add a QA scenario (qa/scenarios, area Simulation) at 1366 and 1920, ui_kit_lint, fmt, clippy, tests of the 21 scoped crates, evidence, PR.
