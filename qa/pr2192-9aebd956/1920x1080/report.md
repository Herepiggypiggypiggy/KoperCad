# KoperCAD QA run

Platform linux, window sizes 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/s4/kopercad-pick`, built 1796207993 (unix time), source at git 697473b245.

> **WARNING: the program is older than the newest source file by 416 s, it was built before the latest change** The pictures may not show the current code.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Parts imported from a table are found by Place from a list without a restart (187202-import-then-place-from-list) | Parts | 1366x768 | pass | - | 1 |
| Parts imported from a table are found by Place from a list without a restart (187202-import-then-place-from-list) | Parts | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
