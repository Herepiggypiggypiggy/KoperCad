# PR 2168 evidence

Code at git f71ed2dfbb82ee88c29f498da02da168dd469940 (this folder is the only later commit). Baseline: clean main ca6bd9506 (ca6bd950). Sizes 1366x768 and 1920x1080, `check_layout` in every scenario.

| Scenario | Head f71ed2df | Main ca6bd950 |
|---|---|---|
| 91082-numbering-long-prefix-keeps-buttons (guard, 1366x768) | pass | FAIL: sample line still wraps (`LINE-3-WIRE-2` on screen) |
| 91085-numbering-long-prefix-keeps-buttons-1920 (guard) | pass | FAIL: same |
| 91084-issues-absurd-hole-is-a-row (guard, both sizes) | pass | FAIL: no "8 errors" pill, no hole row |
| 91083-issues-long-list-scrolls | pass, both sizes (UI pass 42 to 50 ms for 1,000 rows) | pass (96 ms, a measurement, not a guard) |
| 91080, 91081 | pass | pass |

Run on head: `scripts/qa.sh --only 9108`: 10 runs, 0 failed; the 6 S4 findings are "controls may overlap" notes from stacked dialogs (see `head/report.md`).

Unit and integration tests on this head: fmt, clippy -D warnings (novo-checks, novo-layout, novo-app, novo-reports), tests of novo-checks, novo-layout, novo-app and novo-tests `hostile_inputs` all pass (the rail length that used to abort with a 7e17-byte allocation is clamped).

Fixture scan, `kopercad-cli` over all 120 fixtures in qa/fixtures: only `cabinet-heat-tiny-enclosure` (rails longer than the plate) and `rails-odd` gain a "Hole or cut-out data" row, plus the new `chk-hole-junk`. The shipped starter and lesson projects are covered by the `shipped_projects` test and gain no rows.

Pictures: `head/shots/`.
