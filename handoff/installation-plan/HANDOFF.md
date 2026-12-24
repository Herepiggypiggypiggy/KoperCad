# Installation plan page (building kit C5): handoff, 2026-12-23

Paused by the coordinator (session cap). Work is on kopercad branch claude/project-thread-dckoi6 (no PR yet).

Done (PR 1): symbols iec+nfpa/installation/*, letter codes, novo_checks::plan (keys plan.scale, plan.circuit),
Draw > Floor plan panel (novo-app/src/app/floor_plan), circuit tag under each point (novo-canvas scene.rs),
DXF import onto a plan page takes the plan scale. Passing: novo-symbols tests, plan:: tests, floor_plan app tests.

Left for PR 1: tests of novo-workflow, novo-theme, novo-canvas, novo-checks (stopped by a full disk; run
scripts/free-disk.sh first), clippy, QA scenario at 1366 and 1920 with screenshots, then the PR and review
(coordination/review-routing.md). Branch had no kit files changed (PR 3242 not merged yet).

PR 2: routes on the plan, length per circuit written as length_m (novo-checks calc_checks::LENGTH_M) on the
wires behind the breaker or its cable; read the cable length property in novo-examples board/draw.rs first
(one name only). PR 3: overview both ways and an example floor plan.
Kit thread: breakers F<n>, group RCDs F101+, cables W<n>; don't touch novo-examples/src/board/* or the kit fixture.

## Paused again 2026-12-23 18:40 UTC (session cap)
Branch has main merged up to 8a7ff21, menu row, QA scenarios 61900/61900b, qa/fixtures/dxf/ground-floor.dxf, help text,
refreshed lesson registry. Whole workspace run (before the last fixes): only 4 app failures. Registry and help text are
fixed; the lint and egui::Area ones were main's and #3293 fixed them. 230 test groups had passed when stopped.
NEXT: rerun those 4 (cargo test -p novo-app: the_lesson_registry, no_fixed_window, every_window_has_a_short_help,
--test ui_kit_lint), finish the groups after novo-examples gates, clippy -D warnings, run scenarios 61900* and look at
the screenshots, scripts/qa-evidence-build.sh after opening the PR.
