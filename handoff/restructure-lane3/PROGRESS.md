# Progress
- 2026-12-02: PR 1 (slug) pushed on claude/restructure-lane3-slug; novo-util, controller, workflow, parts tests pass, clippy clean, novo-app compiles.
- 2026-12-02: PR 2 (CSV field + guard) prepared locally on claude/restructure-lane3-csv (reports+interop tests pass); pushed only after #2234 merges (max 2 open PRs per lane, no stacking). checks csv_cell and parts quality csv_field left local (different behaviour).
- 2026-12-02: #2234 merged. PR 2 = CSV + crate count 40 + honest table rows.
- mm2 formatting (parts, cables) prepared on claude/restructure-lane3-mm; view3d format_mm is unit-aware and different, stays. Push after #2270 merges.
- 2026-12-02: #2234 #2270 #2279 merged. PR 4 (vec3 into novo-util, four copies: layout collide, thermal radiation, emc field, interop part3d math) ready; thermal unit() and the point types (core/routing/dxf/sim/eplan Pt) not unified yet, need per-copy review.
