# Handoff: cable entries E3

Branch `claude/project-thread-1thsbj` (repo kopercad). Open the PR from it; see PROGRESS.md for the head SHA.

Where things are
- `crates/novo-layout/src/entry_work.rs` (all new logic), tests `crates/novo-layout/tests/entry_work.rs`.
- `drill.rs` calls `entry_work::drill_rows`; `drill_plan.rs` has `Basis::Entry`.
- `model.rs::entries_of` loads entries; `load` also adds a `gland plate <name>` size per plate to `surface_sizes`.
- BOM: `novo-reports/src/bom.rs::entry_sections`, test `tests/entry_bom.rs`.

Decisions
- Entries have no depth in the E1 text, so `depth <mm>` was added (distance from the back wall); without it the hole is at mid-depth (planning rule). This touched `entries.rs` (E1): E2/E4 threads must keep the field when they build `Entry` values.
- Gland hole = the table's clearance hole (`GLANDS.hole_mm`); a plain hole is its typed diameter.
- Nut wrench sizes and thread pitches are typical figures, rows say "typical" until a part is named.
- One gland and one lock nut per entry with a gland size; a plain hole has no parts row.

Run: `cargo test -p novo-layout --test entry_work`, `cargo test -p novo-reports --test entry_bom`.
