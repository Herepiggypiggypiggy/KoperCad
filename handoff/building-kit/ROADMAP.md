# Building kit roadmap

Plan: `handoff/kits/building-kit-plan.md` (on the project mount), rules `building-kit-rules-nen1010.md`.

| Step | What | State |
| --- | --- | --- |
| B1 | Board planner and generator `novo_examples::board`, wizard, template, check, kit 0.2.0 | this PR |
| B2 | Two spec-built examples (apartment, house with charger and heat pump) | this PR |
| B3 | Circuit wizard (one more circuit on an open board) and update from room list | next |
| B4 | Parts library with real maker rows (public data sheets, source tag per value) | next |
| B5 | Board check on the drawing (read devices, not only kept answers): RCD type per circuit, series RCD selectivity, leakage sum | after core C1 |
| B6 | Meter cabinet, sub-board feeder, garden shed, office, shop examples | after B3 |
| B7 | Factory builder into-site mode (`site_tag_prefix`, `site.port`) | after the builder's `into_site` merges |
| B8 | Lessons track "Installation" (plan `handoff/lessons-building/PLAN.md`) | after B1-B4 land |
| B9 | EV / PV / heat pump add-circuit helpers, inspection record | later |
| Core | C1 RCD model, C2 Zs and disconnection, C3 demand, C5 installation plan page, C6 symbols | core lanes, not this kit |

## In-place circuit add (decision 2026-12-24, coordinator)

Today the circuit wizard draws the whole board again and refuses when the open board differs from the
drawing kept at draw time (`board.drawing_fingerprint`, PR 3504). Next, in order, in one PR:

1. Level 1: add the circuit to the open project in one undo step. The new circuit gets its own RCBO
   on the least loaded phase; its sheet, the contents, terminal and cable pages are updated in the
   same step; the main switch and supply are checked against the new total; a full enclosure
   refuses and names the smallest stock enclosure that would fit.
2. Level 2: if an existing RCD group has spare capacity, offer to join it, with the reason shown;
   the user chooses.
3. Level 3 (later): redraw from the room list but carry over the user's positions and edits by tag.

Pieces needed: an append mode in `novo_examples::build` (draw into a non-empty project: reuse the
potentials and strips, new page, no deletion of pages, reports regenerated), `draw_circuit` driven
for the added rows only (x continues after the last circuit sheet), `novo_layout::model::place_device`
into the first free rail slot (rail grows in the same step), routing of the new wires only, then the
board check. Keep `board.rows` and `board.drawing_fingerprint` current after the add.
