# Live in the cabinet

Live (Shift+L, Simulate menu, the rail of Cabinet and 3D) also lights the 2D plate and the 3D view.
Code: `crates/novo-app/src/app/live/cabinet.rs`. `live_tick` advances the plant when the schematic is not
the workspace (`CabinetLive::claim` keeps it to one step per frame, so a split view can show both), the views
paint `wb.live.cabinet.parts`, `live_cabinet_cards` draws the Live card there.

For a split view: paint from `parts`; if the schematic pane is not drawn call `live_tick`, else
`live_snapshot` steps the plant and `parts` needs filling (call `live_tick` before it, the second step is zero).
