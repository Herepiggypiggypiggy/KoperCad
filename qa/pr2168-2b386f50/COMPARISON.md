# PR 2168 evidence

Code at git 2b386f50cb0cf9b0f370e3c5fb2363676b6126ee (this folder is the only later commit). Baseline: clean main 1f45c43c324df23ac3a0d488aa1b931aa2f3cc47. Sizes 1366x768 (and 1920x1080 for 91083 and 91084), `check_layout` in every scenario.

| Scenario | Head 2b386f50 | Main 1f45c43c |
|---|---|---|
| 91082-numbering-long-prefix-keeps-buttons (guard) | pass | FAIL: the sample line is still 3 lines (`LINE-3-WIRE-2` on screen) and the Number row is below the window |
| 91084-issues-absurd-hole-is-a-row (guard) | pass, both sizes | FAIL both sizes: no "8 errors" pill, no hole row |
| 91083-issues-long-list-scrolls | pass, both sizes; UI pass 42 to 50 ms for 1,000 rows | pass; UI pass 96 ms (measurement, not a pass/fail guard) |
| 1610 (4 runs), issue, problem, numbering sets | no failure except 9581 | same 9581 failure on main (`click_text "warnings"`) |

Unit tests: calc limits, `machining_data`, `motor_starter` (novo-checks), novo-app flags tests, all pass.

Pictures: `head/shots/` and `main-1f45c43c/shots/`.
