# Restructure lane 4D: break up giant functions

Scope: cut single functions over 300 lines into named section functions, no behaviour change (pure extraction: same order, same state access, same output). One function per PR. Plan: handoff/codebase-map/RESTRUCTURE-PLAN.md section 7; list: long-functions.csv.

Done
- plan_pxf (novo-interop/eplan/pxf/plan.rs, 613 -> 72 lines) in 11 section functions: merged (#2245).
- single_line (novo-checks/src/single_line/mod.rs, 773 -> 95 lines) in 12 section functions: merged (#2263).
- workpack::build (novo-layout/src/workpack.rs, 441 -> 79 lines) in 8 functions: merged (#2271).
- kit_plan (novo-reports/src/kitting/plan.rs, 436 -> 62 lines) in 12 functions: PR open.

Parked (finished locally, waiting for conflicts to clear)
- view3d_show (novo-app view3d.rs, 1,952 lines): generator `gen_view3d_show.py` and `view3d_show-wip.patch` on the project mount in handoff/restructure-lane4d/. Waits for the heat PRs (#2239 and follow-up) that edit view3d.rs.
- cabinet_show: waits for the heat PRs; ask the coordinator first.

Next: other functions over 300 lines in files no open PR touches (check against open PR file lists first), biggest first.
