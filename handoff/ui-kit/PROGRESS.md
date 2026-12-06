# UI kit: progress log

2026-12-05 08:35 UTC thread started from the readiness plan (T1). Read PLAN.md section 5, novo-theme and the icon gallery.
2026-12-05 09:00 UTC kit components written in novo-theme/src/kit with tests (19 pass).
2026-12-05 09:20 UTC gallery window and command view.ui_kit_gallery added; lint test written.
2026-12-05 11:41 UTC PR 2477 merged (UI kit, gallery, lint in warning mode). Next: T2 window framework builds on panel_header; migrations lower tests/ui_kit_lint_baseline.txt.

2026-12-05 to 12-06 migration rounds 1 to 8 merged (#2488, #2492, #2494, #2496, #2498, #2500, #2503): calculators, sizing, faults, bench, variants, kitting, safety, drive run, controller pad, outline, colour literals moved to `novo_theme::data`, radios to segmented controls, numbering and terminal edit.
2026-12-06 round 9 (#2506): custom device, wire panel, cable cores, reports builder, compare, controller, parts, macros, autopilot, EPLAN, crane, designer and about 25 more panels. New `kit::dropdown_of_sized`, `kit::number_committed`. Baseline: number fields 27, combo boxes 15, radios 2, sliders 15, colours 24, button-stack 0. What is left is heat, cabinet, view3d (T8) plus two number fields with custom formatters.
