# Wiring flow (readiness plan T5): roadmap

Scope: wire tools in `novo-editor` and canvas interaction, per readiness plan section 4.1 (`/mnt/project-files/handoff/readiness-plan/PLAN.md`).

Already true on main (verified 2026-12-07): pin pick radius is 10 px on screen at any zoom (`PIN_RADIUS`, view.rs); free pins are ringed and a snap ring marks the target while wiring; the wire guide shows the three steps; the route preview uses the same path as the finished wire.

Items, one PR each, in order:
1. Pin context menu on kit rows: Connect from here first, Rename, Properties, Choose part, Go to partner, Rotate, Delete, rest under More. (PR 1)
<<<<<<< HEAD
2. Hover grow and highlight on a pin, valid-target highlight while dragging, connect flash.
3. Keyboard flow (PR 3): Tab picks a pin and Enter ends the wire on it (egui moved focus on Tab, so Enter hit the app menu). Still to check with one test per rule: Esc cancels the segment, second Esc leaves the tool.
=======
2. (PR 2) Pin rings keep a screen size at any zoom, landing pins lit while a wire is in progress, connect flash.
3. Keyboard flow: W, click, click, Enter finishes; Esc cancels the segment, second Esc leaves the tool; Tab cycles candidate pins. One test per rule.
>>>>>>> origin/main
4. (PR 4) End markers: junction dot, connected end and open end clearly different at 57, 100 and 200 % zoom.
5. Cross-page wires: end marker with target page and column, double-click jumps there and back, "Go to other end" in the wire menu.
6. Context-aware status bar tips (shared with T7 markers thread; check before starting).

Open: "Add terminal" and "Add cable core" have no schematic command today; the pin menu does not list them until they exist.
