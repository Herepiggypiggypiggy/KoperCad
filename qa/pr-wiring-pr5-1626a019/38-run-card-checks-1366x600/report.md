# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796102025 (unix time), source at git d80837cce8.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Run card checks on a sized wire: tight corner, hot neighbour (1366x600, the foot of the card) (38-run-card-checks-1366x600) | 3D | 1366x768 | pass | - | 3 |
| Run card checks on a sized wire: tight corner, hot neighbour (1366x600, the foot of the card) (38-run-card-checks-1366x600) | 3D | 1920x1080 | pass | - | 3 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
