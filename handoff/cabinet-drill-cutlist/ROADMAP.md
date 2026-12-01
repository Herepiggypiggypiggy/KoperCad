# Cabinet drill, cut list and plate drawing backlog

Scope: what is still open on main from the CAB feature tests (handoff/feature-tests/CAB) for drill lists, cut lists and plate drawings. Reports owner's earlier work is in handoff/fix-reports-cutlist-plate.

Already done on main before this thread (do not redo): Edit menu undo names (#2033), Routes chips (#2055/#2061), huge-plate template note, off-plate and absurd holes go to "Not read", pilot rows, file name cleaner, "-0 mm scrap".

Found open and fixed here:
1. PR A: rail marks. The cut list called rails "Rail 86" (model id) while the drill plan, template and assembly checklist count "Rail 1" / R1 from the top left; the plate drawing named no rail at all. Now `novo_layout::marks::rail_marks` gives R1.. everywhere, the plate drawing prints the mark at the start of each rail, tags of narrow neighbours move to further rows, and the cut list warns when a rail is shorter than its devices plus 10 mm at each end (`stock::tight_rails`).
2. PR B (merged state: see PROGRESS): `kopercad-cli export plate -o x.dxf` wrote a PDF named .dxf. Now a .dxf output writes DXF (door sheet as `x 2.dxf`), other extensions are refused for plate, drill-plan and template.

Next, in order:
- PR C: duct names. The cut list names ducts D1.. by model id over the whole project (as the wire production report does, tested), assembly/kitting/drill plan count D1.. by position per enclosure, the plate drawing prints no duct marks. Pick one scheme for plate documents without breaking the wire report names.
- Re-export naming (CAB-306): PDFs claim a numbered copy when the earlier file is not recognised as ours; DXF always replaces. Decide one rule, say it in the catalog.
- Door sheet and wiring openings in the plate drawing table; drill cue (327/328) needs a real GPU.

Open questions: none for the owner.

## Scenario 47 (change report PDF never written), red on main 039e75d9
First look (no fix yet): the scenario opens "Issue revision" from Ctrl+K, types the description and presses Enter, but the dialog is still open afterwards with an empty "What changed" field and no error, so no revision exists and "Export change report" only reopens the dialog ("No revision yet"). The field asks for focus once (`revisions.rs` `draft.focused`); suspect that focus is lost when the dialog opens from the command palette, so typed text and Enter go nowhere. Decide app bug (focus) versus stale scenario by reproducing in the app with a probe `shot` after typing; do not edit the scenario to hide an app bug. Owner: this thread, after the duct naming PR.
- Fold into next PR (Lead B): pdf.rs DXF_MARK should use novo_interop::dxf::write::PRODUCER_COMMENT instead of the repeated string.
