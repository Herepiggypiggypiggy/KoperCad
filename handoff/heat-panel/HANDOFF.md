# Heat panel: handoff

- Panel: `crates/novo-app/src/app/view3d/heat_view.rs` (`show(.., cabinet)`); one panel for 3D and the Cabinet
  (panel ids `view3d_heat_panel` and `cabinet_heat_panel`, same `HeatState` as `app.cabinet.heat`).
- Order on screen: Run pinned on top (Simulate bar, Quality, Settings for the next run), then one scrolling column:
  verdict + Cooling selection proposal, Setup (`vents::setup`), Result (`heat::result_actions`: Cooling advice,
  Cooler layout, Cooling what-if, heat-up, ParaView), Display. Run is first because Setup is long.
- 3D placement: beside the view cube from the top (window >= 1100 wide), under it when narrower. Cabinet
  placement: `cabinet/heat_panel.rs`, top right of the plate and left of the Temperature legend card (legend 204 wide).
- The Cabinet no longer has a Heat strip row (`heat::strip`, `simulate_controls` are gone); the rail's Vents and fans
  and `heat.*` commands stay in the workspace they are run from (`run_command.rs`).
- Undo: openings, door seal, fans inside and shell are written to the project by `sync_openings_now`
  (one `Vents and fans` transaction per gesture); `HeatSettings` has no undo stack of its own.
- Add opening: the menu sits on the open opening's row (top Add only when none is selected); picking an opening scrolls
  its form to the top of the column for ~20 frames.
- Lessons: buttons the panel scrolls away are brought into view when a lesson step points at them
  (`HeatState::reveal`, set in `learn/mod.rs`); lesson texts still say "Heat strip" in places (follow-up).
- Open: honest quiet legend states, remaining heat windows to the UI kit, Cabinet legend and Cooling card overlap the
  panel's Cooling selection.
