# PR #2115 evidence, code at git 275e10ac3d

Baseline: clean main a028cd72 (results kept outside the repo). Scenario sets run on both: problem, issue, check, calc, standard, pill, 9400-9402 (plus 9511, 9512 and 1580 on main only).

- 135 scenario/size runs exist on both sides; 133 have the same result.
- Red on this head and not on main: none.
- Red on both (pre-existing, unrelated to this PR): 9 runs.
- Red on main only: 1580, 9511, 9512. They are not in this head's run set, so no conclusion is drawn.
- New scenarios (12 runs): 2086 series and 2190 (already on main since #2086), 91050 and 91051 (this PR). 91050 and 91051 pass at 1366x768; 91051 also at 1920x1080 (91050 now runs at both sizes).

Guard scenarios, run at both sizes on this head and on clean main 6e238a4d (main-6e238a4d/):
- 91051 (Issues rows name their standard): passes at 1366x768 and 1920x1080 on this head; FAILS on main at both sizes ("NFPA 79" not on screen), pictures in main-6e238a4d/shots/.
- 91050 (Esc closes the docked Standards check): passes at both sizes on this head and also on main. K-23 does not reproduce on current main (the tester's build predates #2081), so 91050 is a regression guard only; the PR does not claim a fix for K-23.
