# Restructure lane 2: crate boundaries

Scope: items 2.1, 2.2, 2.4, 2.5 of `handoff/codebase-map/RESTRUCTURE-PLAN.md` (wave 1). Each a small behaviour-preserving PR. 2.3, 2.6, 2.7 are later waves.

- 2.4 novo-heatview off novo-cfd: merged as #2228
- 2.2 novo-ai off novo-py: snapshot JSON helpers to `novo_reports::snapshot` (PR open)
- 2.5 dropped: pdf and interop already link no wgpu or egui and use canvas::model
- 2.1 novo-app off novo-tests at runtime (needs a new crate or a coordinator-approved home)
