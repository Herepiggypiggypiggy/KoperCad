# Live in the cabinet

Live (Shift+L, Simulate menu, the rail of Cabinet and 3D) also lights the 2D plate and the 3D view.
Code: `crates/novo-app/src/app/live/cabinet.rs`. `live_tick` advances the plant when the schematic is not
the workspace (`CabinetLive::claim` keeps it to one step per frame, so a split view can show both), the views
paint `wb.live.cabinet.parts`, `live_cabinet_cards` draws the Live card there.

In a split view `split_show` calls `live_tick` when a Cabinet or 3D pane stands beside a focused drawing,
an unfocused schematic pane keeps its wire colours (`live_pane_wires`), and Live stays on while any pane
can show it. The operate card is on the focused pane only.
Plate and door controls: `app/live/plate.rs`; the view stores a PlateInput and `live_plate_apply` works it after the view is drawn. 3D can reuse it.
