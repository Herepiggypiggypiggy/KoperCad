# UI kit (readiness plan T1): roadmap

Scope: `novo_theme::kit` (one control standard), the gallery window, and the UI kit lint test.
Plan: `handoff/readiness-plan/PLAN.md` section 5.1, milestone M1 (merged behind the old UI, lint in warning mode).

Done (PR 1, branch claude/project-thread-6dk8or):
- NumberField, switch, dropdown (search from 8 items, recent first), PropertyRow, provenance pill, menu / context_menu (12 rows plus More), panel_header.
- Existing and reused: segmented, tabs, primary/ghost/danger button, table, banner, collapsing_section.
- Gallery: Ctrl K "UI kit gallery" (`view.ui_kit_gallery`).
- Lint: `crates/novo-app/tests/ui_kit_lint.rs`, modes warn (default), ratchet, error, baseline.

Next, in order:
1. Window framework v2 (T2) builds on `panel_header`; wire it into `panel.rs` and `panel_dock.rs`.
2. Migrate panels to the kit one area at a time (heat first, T8); each PR lowers the lint baseline.
3. Simulation panel contract (plan 5.2) as a kit component: Setup / Run / Result / Display, legend slot.
4. Sortable and resizable Table headers, keyboard navigation (table.rs covers header, rows, widths only).
5. M3: flip the lint to `error` (set `KOPERCAD_UI_LINT=error` in CI or make it the default).

Open questions: should Checkbox and Slider get kit wrappers, or stay raw egui with lint rules only?
