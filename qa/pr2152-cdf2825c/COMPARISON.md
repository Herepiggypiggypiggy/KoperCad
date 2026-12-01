# PR 2152 evidence, addendum at cdf2825c

Code at git cdf2825ccc2a64b87d70c4fc8649f8a3ea97e9d7 (this folder is the only later commit). Replaces the reading of `qa/pr2152-deef74cc`. Baseline: clean main 01d2af6af003b03b70b3005b514e0ce80af5caa1 (its pictures are in `qa/pr2152-deef74cc/main-01d2af6a/`). Sizes 1366x768 and 1920x1080, `check_layout` in every scenario.

What changed after review: the motor-starter lesson fixtures no longer gain errors. A terminal ends a wire run for this check (cable cores against the wires above a strip), parallel wires between the same two pins are runs of their own, and a branch point numbered segment by segment is an Info note, not an error. "A number on more than one net" stays a warning. The 1610 scenarios are back to main's text and counts (7 errors and 8 warnings in the Build mode banner; the "5 errors" pill).

| Scenario | Head cdf2825c | Main 01d2af6a |
|---|---|---|
| 91081-issues-wire-number-conflicts (guard) | pass, both sizes | FAIL both sizes (no "1 error" pill, no split row) |
| 91080-autopilot-house-rules-fit | pass, both sizes | new scenario |
| 1610-build-banner-issues, 1610-duct-crossing-issues (4 runs) | pass, unedited | pass |
| 7372-numbering-centre | pass | pass |
| 08-autopilot, 59-numbering-scope, lesson sets (61, 81, 83, 94, 150, 21222) | pass, except 59-acceptance-multipage (`F1`, `K1` not in the project data) | same acceptance failure; 59-numbering-scope fails on main |

Unit test `issues_numbering` (novo-reports): the lesson cabinet fixture gets no wire-number row across terminal X1 and no error from its numbered branches; the tester fixture still gets "carries 101 and 102" and "without the number".
