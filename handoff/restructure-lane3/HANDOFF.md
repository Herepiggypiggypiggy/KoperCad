# Handoff
- novo-util (pure, no deps) created in PR 1 (approved by coordinator). Callers keep thin local wrappers where behaviour differs (fallback names, digit prefix, accent folding, 48-char limit, reserved Windows names).
- Slug copies: variants.rs, controller propose.rs, workflow manual.rs, parts custom_device.rs and bulk.rs (a fifth copy the map missed).
- CSV: reports/export.rs and interop/sheets/files.rs are identical (unify). checks csv_cell lacks CR quoting and parts quality.rs csv_field adds an apostrophe guard: different behaviour, keep local unless owners agree.
- Avoid files touched by open PRs 2221 (cli), 2228 (heatview), lanes 5a-5d.
- Lane 8 owns novo-util/src/complex.rs (approved); do not touch; expect lib.rs module-list merge, resolve by keeping all lines.
