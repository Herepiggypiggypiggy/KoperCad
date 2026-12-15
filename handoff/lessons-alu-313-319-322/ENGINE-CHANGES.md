# Engine changes made by the ALU-313 writer (novo-learn, crates/novo-learn/src/check.rs), 2026-12-15
Two new state checks so a lesson can tick honestly on issuing a revision and on locking a page:
- `expect = { revisions = N }` holds when the project has at least N issued revisions.
- `expect = { page_locked = "Main circuit" }` holds when that page (name or title) is locked with a revision.
Other ALU lanes (319, 322) may use them; do not add a second copy. Test: `cargo test -p novo-learn revision_and_page`.
Command `revision.issue` as a check ticks when the window OPENS, so never use it to mean "issued".
