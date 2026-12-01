# PR #2115 evidence, code at git 275e10ac3d

Baseline: clean main a028cd72 (results kept outside the repo). Scenario sets run on both: problem, issue, check, calc, standard, pill, 9400-9402 (plus 9511, 9512 and 1580 on main only).

- 135 scenario/size runs exist on both sides; 133 have the same result.
- Red on this head and not on main: none.
- Red on both (pre-existing, unrelated to this PR): 9 runs.
- Red on main only: 1580, 9511, 9512. They are not in this head's run set, so no conclusion is drawn.
- New scenarios (12 runs): 2086 series and 2190 (already on main since #2086), 91050 and 91051 (this PR). 91050 and 91051 pass at 1366x768; 91051 also at 1920x1080 (91050 is 1366x768 only by its @sizes header).

Guard honesty: 91051 expects the standard name on an Issues row, which main does not print, so it should fail on main; I did not run it on a main build. 91050 guards K-23, which does not reproduce on current main (the tester's build predates #2081), so it is a guard only and cannot fail on main.
