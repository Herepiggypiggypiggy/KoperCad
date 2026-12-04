2026-12-03 19:00 UTC opened PR #2372 draft: page_map, make_room, tidy_wires, edit_score, 4 edit prompts; QA 2372 running
2026-12-03 20:00 UTC QA 2372 and 2372b pass at both sizes on head 001a4878; PR #2372 un-drafted, head sent to coordinator
2026-12-03 20:35 UTC regression baselined on clean main ade9fd5b (guard fails on main, regressions and ask-claude unchanged); evidence in qa/pr2372-001a4878/BASELINE.md on the mount
2026-12-03 23:50 UTC opened PR #2395 (cross reference check: xrefs.rs, notes before delete/replace/rename, Cross references changed line, edit_score xref terms, page_map linked_elsewhere, prompt edit-contactor-with-far-contact); QA 2395/2395b pass; guard fails on main 9db4235e
2026-12-04 01:10 UTC PR #2395 merged; PR #2400 build_circuit uses free regions then make_room; QA 2400 passes, guard fails on main
