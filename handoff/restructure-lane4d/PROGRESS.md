2026-12-02 15:10 UTC plan_pxf cut into section functions; novo-interop tests same counts, clippy clean. view3d_show done locally and parked for the heat PRs.
2026-12-02 16:40 UTC single_line cut into section functions (parents, tree_order, boxes, find_runs, branch_currents, supply_current, link_pass, closing_notes ...); novo-checks tests same counts, clippy clean. PR opened.
2026-12-02 18:30 UTC single_line merged (#2263). workpack::build cut into card functions (rail, duct, device, wires, labels); novo-layout tests same counts, clippy clean. PR opened. view3d_show still waits for #2239.
2026-12-02 19:50 UTC workpack::build merged (#2271). kit_plan cut into pick and shopping functions; novo-reports tests same counts, clippy clean. PR opened. Disk filled twice: scripts/free-disk.sh frees little, rm -rf the shared target and rebuild. view3d_show still waits for #2239.

- 2026-12-02: #2286 export_project merged. `cabinet` (novo-reports assembly.rs) 454 -> 29 lines, PR below.
- 2026-12-02: `export_project` (novo-interop aml/write.rs) 430 -> 46 lines, PR #2286 (even: even lead + Main A). #2278 kit_plan merged.

- 2026-12-02: #2295 cabinet merged. `plan_table` (novo-interop sheets/plan.rs) 425 -> 63 lines, PR below.

- 2026-12-02: #2297 plan_table merged. `draw` (novo-interop eplan/pxf/draw.rs) 422 -> 32 lines, PR below.

- 2026-12-02: #2300 draw merged. `cabinet` (novo-commissioning build.rs) 414 -> 59 lines, PR below.

- 2026-12-02: #2303 commissioning cabinet merged. `apply_one` (novo-parts recipes/apply.rs) 414 -> 22 lines, PR below. view3d_show still waits for #2239.
