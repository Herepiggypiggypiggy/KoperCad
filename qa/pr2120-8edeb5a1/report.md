# PR 2120 evidence

source at git 8edeb5a1653ab825cb03eec61c12eb8b834aeac6 (HEAD.txt)

Sizes 1366x768 and 1920x1080, check_layout in 2053 and 2053b. `scripts/qa.sh --only <n>`, Linux.

| Scenario | Runs | Result |
| --- | --- | --- |
| 2053 / 2053b refusal shows once (new guard) | 2 | 2 passed, 0 findings |
| 2049 inspector heat fields | 4 | 4 passed, 0 findings |
| 2051 estimate flag | 2 | 2 passed, 0 findings |

Guard on clean main: with the fix removed, 2053 fails (`expect_not "(x2)"`, 1 run, 1 failed). A probe printed the edit sent on frames 175 and 176 after one Enter before the fix.

Screenshots: 2053 and 2053b as small JPEGs.
