# KoperCAD QA run

Platform linux, window sizes 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target-shared/debug/kopercad`, built 1796100644 (unix time), source at git 65dda09471.

> **WARNING: the program is older than the newest source file by 2965 s, it was built before the latest change** The pictures may not show the current code.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| 3D Heat: a fan inside the cabinet goes into a Quick 3D run and the run finishes (1942-3d-heat-fan-inside-quick-run) | 3D | 1366x768 | pass | - | 1 |
| 3D Heat: a fan inside the cabinet goes into a Quick 3D run and the run finishes (1942-3d-heat-fan-inside-quick-run) | 3D | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
