# SCH fixes: progress
- 2026-11-30: fixes written, workspace clippy clean, tests for changed crates pass.

## 2026-12-01 grid and placement follow-up
- Found: Motor starter DOL macro had its motor at y=150 (off the 4 mm grid in every placement): now 152, unit test `a_placed_circuit_has_every_symbol_on_the_grid`.
- Found: Place from a list and Place macro on an empty page started at the sheet corner (0,0), on the ruler outside the frame: now start 20 mm inside (`EMPTY_PAGE_START`), tests in novo-workflow and `a_list_on_an_empty_page_lands_inside_the_frame`.
- Scene dump gains `grid_summary` (off grid, symbols, grid, outside frame) and `contents_summary` (also in #2096); scenarios 20168, 20169 (macro, all symbols on the grid) and 20174 (list inside the frame).
- Open: Test B queue from the coordinator (inspector tag edit silent revert, Place macro search focus, terminal proposals, CJK page titles, Light theme at 1366, NFPA distribution and loads).
## 2026-12-01 follow-up PR: pictures for the unpictured items
- Scenarios 20165-20171: coil centre click (both sizes), 3p from a list in Place, macro placed on the grid (both sizes), Contents row over the generated pages (both sizes). No app code changed; source is main 5ba5ac54.
- Clean-main baseline (847f545, before #2016): only the coil centre scenarios fail there, as expected.
- Not pictured: straighten for delete corner (covered by the editor unit test; needs an open-ended U-bend wire the harness cannot draw yet).
