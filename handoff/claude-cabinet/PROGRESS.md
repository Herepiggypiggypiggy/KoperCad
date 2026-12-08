# Progress
- 2026-12-03 build_cabinet + view_cabinet + cabinet score + 3 bench prompts; novo-ai tests 88 pass, clippy clean. PR opened (see MAIN-HANDOFF).
- 2026-12-03 #2373 merged. Heat re-plan inside build_cabinet: heat_check, place_fresh, heat_replan in cabinet_build.rs; 2 new tests.
- 2026-12-07 #2411, #2450 (picture wire look), #2449 (junction wires routed) merged; golden baseline refreshes #2458, #2512, #2513. Junction links are now the shortest spanning tree by plate distance (chain in wire id order when devices are not placed): `junction_tree` in novo-routing model.rs. Next: build_cabinet on the novo_layout planner (branch cab-move).
- 2026-12-08 #2561 merged. build_cabinet and the Cabinet window now share one planner: novo_layout::autoplan (plan, surface_split, surface_plans, moved from app/cabinet/rules.rs); cabinet_build.rs plan() and door_devices() call it. No behaviour change; regression test push_buttons_go_to_the_door_like_the_cabinet_windows_place_all.
