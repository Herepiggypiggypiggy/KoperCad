# Handoff: macros on the grid

Branch `claude/project-thread-tprbeb` (from main 2f957d94). One PR. Evidence on the mount: `qa/pr<N>-<sha8>/`.

Resume: `cargo test -p novo-tests --test suite macro_grid`, `cargo test -p novo-editor --test editing grid`,
`scripts/qa.sh --only on-grid`, `scripts/qa.sh --only snap-to-grid`.

Traps
- The grid in the editor is `editor.grid` (default `novo_symbols::GRID`, 4 mm); `PlaceOptions.grid: None` means 4 mm.
- Coordinate-wise snapping keeps corners aligned with pins only because every library pin offset is a multiple of 4 mm
  (tested in all eight orientations). A symbol with pins off 4 mm would break that.
- Starter macros moved by up to 2 mm: `orthogonal_routes` now avoids heights already used by other wires.
- The scene dump's `off grid: N` now counts pins, junctions and wire corners as well as symbol origins.
