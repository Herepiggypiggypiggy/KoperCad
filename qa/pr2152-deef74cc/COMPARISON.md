# PR 2152 evidence

Code at git deef74ccdd7f43abcf568ca84329e3ba670fb15f (this folder is the only later commit). Baseline: clean main 01d2af6af003b03b70b3005b514e0ce80af5caa1. Sizes 1366x768 and 1920x1080, `check_layout` in every scenario.

| Scenario | Head deef74cc | Main 01d2af6a |
|---|---|---|
| 91081-issues-wire-number-conflicts (guard) | pass, both sizes | FAIL both sizes: no "2 errors" pill, the split and duplicate rows are not errors |
| 91080-autopilot-house-rules-fit | pass, both sizes | not run (new; the grid is the fix) |
| 1610-build-banner-issues | pass (13 errors, 8 warnings) | pass (7 errors, 8 warnings) with the old counts |
| 59-numbering-scope | pass | FAIL: "share one number" text moved behind "?" (scenario was stale) |

Sets run on head (issue, problem, numbering, autopilot, 59-, 7372, 2844, 91080, 91081, and every scenario naming an error or warning count): no failure that main does not also have. Present on both: 9581-issues-very-long-row-wrap (`click_text "warnings" Button`) and 59-acceptance-multipage (`F1`, `K1` not in the project data). Remaining S4 overlap hints are the same docked-window stacks main shows.

Pictures: `head/shots/` and `main-01d2af6a/shots/`.
