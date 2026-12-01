# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 4 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target2/debug/kopercad`, built 1796142408 (unix time), source at git 2b66b4aef0.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Esc closes Calculations, Ask Claude and the docked Standards check, one at a time (91050-esc-closes-docked-standards) | Check | 1366x768 | pass | - | 5 |
| Esc closes Calculations, Ask Claude and the docked Standards check, one at a time (91050-esc-closes-docked-standards) | Check | 1920x1080 | pass | - | 5 |
| Issues list: findings of a ticked standard say which standard (91051-issues-rows-name-their-standard) | Check | 1366x768 | pass | - | 2 |
| Issues list: findings of a ticked standard say which standard (91051-issues-rows-name-their-standard) | Check | 1920x1080 | pass | - | 2 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
