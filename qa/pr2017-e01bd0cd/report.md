# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/ktarget/debug/kopercad`, built 1796057878 (unix time), source at git e01bd0cdf7.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| 3D view: wheel zoom out keeps the scene in view, Place list and Esc, door stays reachable, empty state (186790-3d-navigation-and-editing-fixes) | 3D | 1366x768 | pass | - | 5 |
| 3D view: wheel zoom out keeps the scene in view, Place list and Esc, door stays reachable, empty state (186790-3d-navigation-and-editing-fixes) | 3D | 1920x1080 | pass | - | 5 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
