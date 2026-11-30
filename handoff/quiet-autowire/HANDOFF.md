# Quiet auto-wire (qa-weird 01 #5, 03 I?, 13 #1, 17 #4/#5, 18 #5)

Done:
- Auto connections default to Ask (proposals, Enter accepts, Delete declines); nothing is drawn on its own. Draw and Never stay in Preferences > Connections. A running lesson forces Draw (`dock.rs sync_connect_mode`).
- Wire and cable tools own the click over a problem triangle (`view.rs`), so a triangle on a pin ring no longer opens the popover or leaves a half-started wire.
- Cable line: all free wires between the same two parts as a touched wire join as cores (`tool.rs finish_cable`).

Open (not done): wire router still refuses to share length with a wire of the same potential (qa-weird 17 #4); needs net-aware `overlap::plan_route`.
