# Heat panel: handoff

- Panel: `crates/novo-app/src/app/view3d/heat_view.rs` (`show`). Order on screen: Run (Simulate bar, Quality,
  Settings for the next run), then Setup (the old Vents and fans body, `vents::setup`), Result, Display.
  Run is first, not second as in the plan, because Setup is long and Simulate must be in reach at 1366x768.
- Placement: right side under the view cube, as before (left collides with the inspector, rail card and wire runs). The column scrolls.
- Undo: openings, door seal, fans inside and shell are written to the project by `sync_openings_now`
  (one `Vents and fans` transaction per gesture); `HeatSettings` has no undo stack any more
  (`begin_edit`/`end_edit` only group a drag).
- Panel below the fold at 1366x768: QA scenarios 75 and 110 scroll the column before expecting the opening's form.
