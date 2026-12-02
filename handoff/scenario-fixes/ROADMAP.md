# Scenario fixes (unowned failing scenarios) roadmap
Scope: QA scenarios failing on clean main that no thread owns (list from qa/pr2086-a199435d/COMPARISON.md, then the @slow run on main 847f545).
Done: 7371, 7391, 7391b, 36, 2413 refreshed (#2108, merged); 9511 and 9512 step to 4 of 6 on the -T1 triangle (#2110).
Scenario 70 (#2140): light curtain click moved beside the wide relay at 1920. Done in #2131: 61-3d-heat-wire-ducts at 1366 (wait_s), sweep 90 harness (restart on lost keyboard; 0 missing of 378), scripts/qa-generate.sh for 1905 and 21077-scale-frames. Open question: command field loses typing after a long command run (shell thread if reproducible).
Skipped as owned elsewhere: 1580 (#2098), 37 (#2094), 1583/17300/1809 (#2091), 611/1790, 450/460/470/1584.
