# KoperCAD QA run

Platform linux, window sizes 1366x768. 1 run(s): 1 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/kopercad/target/debug/kopercad`, built 1796081680 (unix time), source at git 90c631c1fc.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| 3D: a maker model three times too big is marked and the Position box says so (7630-3d-model-size-mismatch-1366x768) | 3D | 1366x768 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
