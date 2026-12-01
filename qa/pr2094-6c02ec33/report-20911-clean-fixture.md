# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796133353 (unix time), source at git b6d71995d0.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Skipped keymap.txt lines keep their warning triangle after a project opens (20911-keymap-skipped-lines-warning) | Shell | 1366x768 | pass | - | 2 |
| Skipped keymap.txt lines keep their warning triangle after a project opens (20911-keymap-skipped-lines-warning) | Shell | 1920x1080 | pass | - | 2 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
