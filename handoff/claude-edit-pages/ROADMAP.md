# Roadmap: Claude edits existing pages
Goal: Ask Claude edits a hand-drawn page like a careful colleague: understands what is there, inserts without breaking or overlapping, re-routes what it disturbed, keeps tags and references, shows a clear change set.
Done (PR #2372): page_map tool, make_room and tidy_wires actions, Diff lines for moved existing parts and re-routed wires, edit_score (intact/calm/new work/tidy), 4 edit benchmark prompts (16 total), prompt section, QA 2372 (replay).
Next, in order:
1. After #2371 (build_circuit) merges: let build_circuit take a target region from page_map free_regions and call make_room itself when none fits.
2. Insert into a rung: split an existing wire and put a part in series (insert_in_wire), keeping the wire number and re-routing both halves.
3. Replace a device in place (swap symbol, keep tag, wire, references) and delete-and-heal (remove a part, bridge its wire).
4. DONE in PR #2395: cross references: after an edit, check contacts/coils still point at each other (page_map lists xref counts); renumber only on request.
5. Real-model scores for the 4 edit prompts (--bench --real, owner's key); tune prompt from them.
6. Multi-page edits with the multi-page lane (insert a page, links).
Open: coordinate with cabinet-from-schematic and multi-page lanes through the coordinator.
