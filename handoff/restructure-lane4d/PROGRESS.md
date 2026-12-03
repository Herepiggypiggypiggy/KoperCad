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

- 2026-12-03: #2309 apply_one merged. `propose` (novo-controller import/propose.rs) 765 -> 34 lines, PR below. Remaining >300 list: see HANDOFF (pure engines first: view3d crane build, tablemap suggest_column, thermal setup new, layout rules plan_once, core command execute / project check, checks circuit evaluate / starter size_starter, emc field evaluate, tablepreview read_row, plate_drawing, eplan nets rebuild_nets, routing route_connections, learn lint_lesson; UI ones need G4).

- 2026-12-03: #2311 propose merged (with the string fix and a skip-reason test). `suggest_column` (novo-parts tablemap.rs) 417 -> 17 lines, PR below.

- 2026-12-03: `lint_lesson` (novo-learn lint.rs, 305 lines) cut into `lint_links`, `lint_step` (`lint_texts`, `lint_targets`, `lint_expect`, `lint_predict`, `lint_solve`) with a `Cx` struct. G1-G3 pass; strings and comments identical; G4 N/A (no UI).

- 2026-12-03: `rebuild_nets` (novo-interop eplan/nets.rs, 326 lines) cut into a `Rebuild` state struct and one function per rule (`join_by_position`, `join_t_joints`, `facing_runs`, `back_node_legs`, `join_conductors`, `pair_interruptions`, `join_bridges`, `collect_nets`, `report_findings`). G1-G3 pass; strings identical; G4 N/A.

- 2026-12-03: `plate_drawing` (novo-layout plate_drawing.rs, 330 lines) cut into `Cx`, `plate_outlines`, `taken_texts`, `rail_duct_marks`, `device_tags`, `hole_marks`, `ordinate_dimensions`, `overall_dimensions`. G1-G3 pass; strings identical; G4 N/A (pure engine; drawing data only).

- 2026-12-03: `Setup::new` (novo-thermal setup.rs, 397 lines) cut into a `Mesh` struct (with `cells_of`) and `blockage`, `plate_cells`, `walls`, `device_cells`, `obstacle_sources`, `opening_ports`, `circulation`, `heatsinks`, `capacities`, `jets`. Same order of the two error checks (device outside, vent without area). G1-G3 pass; strings identical; G4 N/A.

- 2026-12-03: `read_row` (novo-parts tablepreview.rs, 339 lines) cut into `Field`, `read_cell`, `read_measure`, `read_class`, `read_price`, `read_kind`, `read_wire` and `check_draft` (the row-level checks). G1-G3 pass; strings identical; G4 N/A.

- 2026-12-03: `crane::build` (novo-view3d crane.rs, 553 lines) cut into a `Cx` of frame sizes, a `Hook` and one function per part of the crane (`runway_beams`, `end_trucks`, `control_box`, `girder`, `trolley`, `drum`, `hook_block`, `load`, `slack_rope`, `limit_flags`, `travel_limits`). G1-G3 pass; strings identical; G4 N/A (scene data only, no drawing code). Note: `cargo clippy -D warnings` on novo-view3d alone stops at a dead-code warning in novo-editor (`Editor::refuse`), already on main.

- 2026-12-03: `evaluate` (novo-emc field.rs, 342 lines, EMC-19 and EMC-20) cut into a `Cx`, `device_field` (EMC-19 per device), `induced_in_run` (EMC-20 per signal run) and `rule_status`. G1-G3 pass; strings identical; G4 N/A.

- 2026-12-03: `evaluate` (novo-checks calc/circuit.rs, 379 lines, the circuit judgement) cut into one function per check: `overload`, `voltage_drop`, `breaking_capacity`, `withstand_maximum`, `short_circuit_minimum`, `earth_fault`. Rows are pushed in the same order. G1-G3 pass; strings identical; G4 N/A.

- 2026-12-03: `size_starter` (novo-checks calc/starter.rs, 356 lines) cut into `Need`, `fail`, `contactors_for`, `fuse_scheme` and `breaker_scheme`. The two schemes keep their early returns through `Result` and `?`. G1-G3 pass; strings identical; G4 N/A.

- 2026-12-03: `route_connections` (novo-routing model.rs, 315 lines) cut into `Cx`, `Pending` (what the connections asked for), `route_connection`, `entry_leg`, `cross_structure`, `same_structure`, `route_constraints`, `plan_structures` and `settle`. G1-G3 pass; strings identical; G4 N/A.
- 2026-12-03: `plan_once` (novo-layout rules.rs, 394 lines) cut into `Cx`, `Resolved`, `resolve`, `build_rows`, `between_with`, `place_rows` and `emit`. G1-G3 pass; strings identical; G4 N/A.
- 2026-12-03: `regroup` (novo-layout regroup.rs, 431 lines) cut into `select_pool`, `build_rows`, `wiring_links`, `wiring_goal`, `kinds_and_zones`, `heat_goal`, `current_order`, `start_search`, `improve`, `gain`, `traded_off`, `extra_rule_breaks`, `moves_for` and `figures_notes`. G1-G3 pass; strings identical; G4 N/A.
- 2026-12-03: `Tx::execute` (novo-core command.rs, 385 lines) cut into a router over six group functions (`exec_pages`, `exec_drawing`, `exec_potentials`, `exec_blocks`, `exec_cabinet`, `exec_rest`) with a private `Routed` enum; arm bodies moved verbatim. G1-G3 pass; strings identical; G4 N/A.
- 2026-12-03: routing test for `Tx::execute` (novo-core command.rs): every Command variant has a sample and reaches exactly one group; `exec_rest` now returns `Routed` too. Follow-up asked by Main A on #2332.
- 2026-12-03: `Project::check` (novo-core project.rs, 330 lines) cut into one `check_*` fn per record kind, `indexed_referrers` and `check_attached_texts`; `check` keeps the order of the checks. G1-G3 pass; strings identical; G4 N/A.
- 2026-12-03: `Renderer::render` (novo-view3d renderer.rs, 617 lines) cut into `setup`, `item_instances`, `wire_instances`, `assemble`, `shadow_casters`, `prune_meshes`, `upload_overlays`, `upload_instances`, `prepare_occlusion`, `write_globals`, `shadow_pass`, `ssao_passes` and `main_pass` with a `View` struct. G1-G3 pass; strings identical; G4: 42 offscreen renders of the GPU test scenes on llvmpipe (software Vulkan) are pixel-identical before and after (FNV hash per image). Evidence under handoff/restructure-lane4d/evidence/.
- 2026-12-03: `View3d::show` (novo-view3d widget/show.rs, 416 lines) cut into `camera_step`, `start_drag`, `orbit_and_pan`, `trackpad_pan`, `wheel`, `zoom_at_pointer`, `marquee_and_grab`, `hover`, `clicks`, `keys` and `finish` with an `Input` struct. G1-G3 pass; strings identical; G4: a scripted headless run of 360 frames (clicks, drags, wheel, marquee, item drag, cube, keys) prints identical output before and after. Harness in handoff/restructure-lane4d/tools/.
- 2026-12-03: `Qa::step` (novo-cli qa/steps.rs, 715 lines) cut into a router over `steps_setup`, `steps_capture`, `steps_input`, `steps_expect` and `steps_rest`; arm bodies moved verbatim, each group returns whether it took the step. G1-G3 pass; novo-cli test result lines identical; G4 N/A (the QA runner itself, no app UI). Note: the container disk filled (target dir 59 GB); removed target and rebuilt.
- scale_bench.rs main (388 lines) cut into save_project_option, file_steps, model_queries, redraw, edits, options_steps, number_wires, engines, cabinet_steps, finish. Same 50 benchmark rows and notes before and after (only a timing inside a note differs); strings identical; no pub changes.
- example_crane draw (600 lines) cut into supply_page, hoist_page, travel_page, plain_control_pages, drive_command_page, parts_and_cables with Nets and Strips structs. G4: project JSON hash for plain and sim identical before/after (284952 bytes 12cd555abc6aaf16; 278807 bytes 0c776984974c17ce); crane tests 41 passed both; strings identical; no pub changes.
- example_filling draw (536 lines) cut into nine page functions with a Shared struct. G4: project JSON hash identical before/after (283382 bytes c11201294974533c); filling tests 2 passed both; strings identical; no pub changes.
- example_mcc draw (475 lines) cut into six page functions with a Shared struct and a module-level dol_feeders(). G4: project JSON hash identical before/after (188551 bytes b7cac6a4ab35809f); strings identical; no pub changes.
- live_view (962 lines) cut into live_escape, live_snapshot and seven section methods with Snap, Hands and CardOut structs. G4: scripted app run 2116 frames, mesh identical on 2086 stable frames, state identical on all; novo-app lib tests 2639 passed both; strings identical; no pub changes.
- run_command (workbench.rs, 742 lines) split into eight command group methods; G4 whole-app frame and state hashes over every command id in schematic, cabinet and 3D states, state identical on all 1158 runs, mesh identical except nine ids that also flake in the old code (toast timing); G2 novo-app lib unchanged (2 cabinet export tests fail on main too in this container). Draft until QA evidence is on the mount.
