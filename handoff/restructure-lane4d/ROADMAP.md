# Restructure lane 4D: break up giant functions

Scope: cut single functions over 300 lines into named section functions, no behaviour change (pure extraction: same order, same state access, same output). One function per PR. Plan: handoff/codebase-map/RESTRUCTURE-PLAN.md section 7; list: long-functions.csv.

Done (each merged, details in PROGRESS.md)
- plan_pxf, single_line, workpack::build, kit_plan, export_project (aml), assembly cabinet, plan_table (sheets), pxf draw, commissioning cabinet, apply_one (recipes), propose (controller import), suggest_column (table mapper).
- 2026-12-03: lint_lesson (#2313), rebuild_nets (#2314), plate_drawing (#2315), Setup::new thermal (#2317), read_row table preview (#2319), crane build (#2321), EMC field evaluate (#2324), circuit evaluate (#2325), size_starter (#2326).

Parked (finished locally, waiting for conflicts to clear)
- view3d_show (novo-app view3d.rs, 1,952 lines): generator `gen_view3d_show.py` and `view3d_show-wip.patch` on the project mount in handoff/restructure-lane4d/. Waits for the heat PRs (#2239 and follow-up) that edit view3d.rs.
- cabinet_show: waits for the heat PRs; ask the coordinator first.

Remaining non-UI candidates: novo-layout rules.rs plan_once, regroup, novo-core command.rs execute and project.rs check, novo-routing model.rs route_connections, novo-view3d render and widget show, novo-cli qa steps `step`, novo-editor menus and view (UI, need G4). Then the large app functions once the heat PRs merge.

Next: other functions over 300 lines in files no open PR touches (check against open PR file lists first), biggest first.
