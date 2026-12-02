# Heat faces: handoff
State 2026-12-02: PR 1 on branch claude/project-thread-0xbzzh (see PROGRESS.md for the PR number).
Why walls looked flat: they shared the temperature scale of the hottest device (30 to 110 C) while walls sit 5 to 15 K over the room, so they were all the cold purple. Plate rear already drew (second copy behind the plate body) but needed the Back view, which was hard to find.
Code: novo-cfd `FlowSolver::wall_surface_temps_both` (inner and outer from one stack: outer = t_out + u (t_air - t_out) / h_out), `CfdSnapshot::wall_outer_field_c`; app `heat_surfaces.rs` (Faces menu, `wall_range`, `hit`), `heat_3d.rs` (`surface_meshes`, `wall_plane`, outside maps lie 2 mm outside the interior box), `heat_legend.rs` (second key "Walls inside/outside (estimate)"), `view3d.rs` (hover line, `Heat3d::look` becomes a camera preset).
Tests: `cargo test -p novo-cfd --test shell`, `cargo test -p novo-app --lib heat_3d`. QA scenario 2230 (menu text fails on main: no Faces menu).
Traps: all wall values are estimates (air next to the wall through the shell stack), never "validated". Plate front and rear show the same sheet temperature (thin steel). The rear wall behind the plate is not drawn (outside the solver grid). Heat3d is Copy: new fields must be Copy.
Resume: scripts/qa.sh --only 2230.
