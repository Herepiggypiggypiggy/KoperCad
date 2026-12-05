# Quiet markers: handoff

- Policy lives in `crates/novo-app/src/app/flags/quiet.rs`: `in_progress(draft)` lists the check kinds that only mean "unfinished" (free pin, no part, no tag, no main function, open wire, lone interruption, pin names, guessed wire). Only yellow Issues flags qualify; red, Calc, Safety, EMC and Layout flags never go quiet.
- `sync_issue_flags` (flags/mod.rs) drops them from the flag store unless revealed. Revealed = Issues list open, or `revealed_at == project revision` (set by Save and F8/Shift+F8). Next edit makes them quiet again. The Problems list itself still reads the full problem list.
- Pin anchored findings now draw on the symbol's top-right corner (`flags/edit.rs` mark_targets); `pin_area` removed.
- Canvas already clusters glyphs into a count when zoomed out (novo-canvas marks).
- Not run here: the QA scenarios that expect triangles right after placing (9401, 9400, 21134, 2015, 15, 9410): they need a Save or F8 first, or may need re-baselining.
