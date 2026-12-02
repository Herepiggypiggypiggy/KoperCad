# Handoff
- novo-util (pure, no deps) created in PR 1 (approved by coordinator). Callers keep thin local wrappers where behaviour differs (fallback names, digit prefix, accent folding, 48-char limit, reserved Windows names).
- Slug copies: variants.rs, controller propose.rs, workflow manual.rs, parts custom_device.rs and bulk.rs (a fifth copy the map missed).
- CSV: reports/export.rs and interop/sheets/files.rs are identical (unify). checks csv_cell lacks CR quoting and parts quality.rs csv_field adds an apostrophe guard: different behaviour, keep local unless owners agree.
- Avoid files touched by open PRs 2221 (cli), 2228 (heatview), lanes 5a-5d.
- Lane 8 owns novo-util/src/complex.rs (approved); do not touch; expect lib.rs module-list merge, resolve by keeping all lines.

## Status: lane 3 finished (2026-12-02)
Merged: #2234 slug, #2270 CSV, #2279 number formatting, #2296 vec3.

## Follow-up for later (revisit after the app split)
Option (b), not started: make `novo-routing::Point`, `novo-interop::dxf::Point` and `novo-interop::eplan::nets::Pt` aliases of `novo-core::Point`.
- Needs WS-02: core `Point` lacks `manhattan` (routing uses it); core has serde and Default that the others do not.
- Public API change in routing and interop (type identity), so G3 must be shown by the PR.
- Not point types: `novo-sim` `analog::motor::Point` (motor operating point) and `novo-tests` `eplan_verify` `Pt` (pin record).
- Left local on purpose (output differs): checks `csv_cell`, parts `quality.rs` `csv_field`, view3d `format_mm`, thermal `unit`.
