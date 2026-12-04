# Roadmap: macros and moved parts on the grid

Scope: a user report said macros (a power supply) land slightly off the grid, stay off it when devices are moved, so
auto-connect fails and wires between them get a dog leg. The high-DPI grid dot size is a separate thread.

Done
- Root cause found: shipped macro builders wrote member coordinates 2 mm off the 4 mm connection grid (14 of 46 macros);
  placing snapped only the macro origin; Move added a grid-multiple delta, which keeps an off-grid part off-grid.
- `novo_wiring::edit::snap_to_grid` (symbols, junctions, wire corners and open ends, reroute fallback), used by
  `place_macro`, Move, arrow-key move, paste, duplicate and the repair command.
- Starter macros drawn on the grid (`Sheet::place`, `junction`, `wire_via`, cross-over heights).
- Edit > Snap to grid (`edit.snap_to_grid`): selection or whole page, one undo step, then auto-connect settle.
- Tests: `crates/novo-tests/tests/suite/macro_grid.rs`, `crates/novo-editor/tests/editing/grid.rs`.
- QA: 188010/188011 (reversing starter lands on grid), 188012 (Snap to grid repairs a symbol placed on a 2.5 mm grid).

Next / open
- Company and user macros saved off-grid are repaired at placement only; the macro file itself is not rewritten.
- No automatic repair on project open (a drawing is never changed without a command); a Check item that counts off-grid
  parts could point at Snap to grid.
