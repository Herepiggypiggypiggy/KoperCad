# Wiring flow (readiness plan T5): roadmap

Scope: wire tools in `novo-editor` and canvas interaction, per readiness plan section 4.1 (`/mnt/project-files/handoff/readiness-plan/PLAN.md`).

Already true on main (verified 2026-12-07): pin pick radius is 10 px on screen at any zoom (`PIN_RADIUS`, view.rs); free pins are ringed and a snap ring marks the target while wiring; the wire guide shows the three steps; the route preview uses the same path as the finished wire.

Items, one PR each, in order:
1. (PR 1, #2530, merged) Pin context menu on kit rows: Connect from here first, Rename, Properties, Choose part, Go to partner, Rotate, Delete, rest under More.
2. (PR 2, #2534, merged) Pin rings keep a screen size at any zoom, landing pins lit while a wire is in progress, connect flash.
3. (PR 3, #2537, merged) Keyboard flow: Tab picks a pin and Enter ends the wire on it (egui moved focus on Tab, so Enter hit the app menu). The Esc rules (one Esc cancels the wire in progress, a second leaves the tool) are pinned by `escape_mid_wire_drops_only_the_unfinished_wire`.
4. (PR 4, #2543, merged) End markers: junction dot, connected end and open end clearly different at 57, 100 and 200 % zoom.
5. (PR 5, #2551, merged) Cross-page wires: "Go to partner" in the interruption menu (under More). G and the double-click on the reference note already jumped; Alt+Left comes back. A double-click on the point itself is not used (the whole arrow is its pin).
6. (#2602, merged) A click on a wire run shows "1 wire" in the status bar (the Inspector stays closed for a picked wire).
7. (#2610, merged) Open wire ends are connectable targets and open ends that meet join in one junction (the double-click halves of a square left loose ends).
8. Context-aware status bar tips: the wire tool already shows the step strip and a status line per state ("Click a pin, junction or wire to start a wire · Esc to stop"). More tips are shared with the T7 markers thread; check before starting.

Open: "Add terminal" and "Add cable core" have no schematic command today; the pin menu does not list them until they exist.
