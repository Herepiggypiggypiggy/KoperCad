# Tin 204, 209 and 210 lessons: roadmap

Scope: all lessons of TIN-204 (3D and review), TIN-209 (Heat I) and TIN-210 (EMC I), per docs/learning/CURRICULUM.md.
Rules: docs/learning/PIPELINE.md plus handoff/curriculum-lead/PIPELINE-with-W1-W36.md (W37: norm content only from norms we hold a readable copy of). QA numbers 29400-29499.

## Done in this branch
- TIN-210: emc-net-classes, emc-check (new), emc-fix-it, emc-on-the-plate, all on `@example:emc` / `@example:pump-station`, path `tin-210`.
- TIN-209: heat-and-sizing (rewritten), cooling-selection (new), cooling-advice, cooling-what-if, cooler-layout (rebased on the pump station), path `tin-209`.
- TIN-204: view-3d, editing-in-3d, build-order-3d, simulate-3d (the last three rebased on the pump station), path `tin-204`.
- App: lessons may open any shipped example by id (`open_gallery_example`); new anchors `emc.check.show_plate` (wire card) and `heat.selection.add`.

## Next
- Real-input walks at 1920 and the 1366 re-run after review findings; scenario files 29400-29424 in qa/scenarios.
- A cabinet-sizing lesson (Size enclosure window, `cabinet.sizing`), not written yet.
- 3D drag and align are walked by real input: QA steps `click_device3d TAG [mods]` and `drag_device3d TAG DX DY [STEPS]`. The editing-in-3d lesson now says to turn Move mode on first (a plain drag draws a selection box).

## Open questions
- Bonding chip is n/a in every shipped example (no part states plate finish): an example gap for the EMC lessons.
