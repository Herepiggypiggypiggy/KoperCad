# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/tgt/debug/kopercad`, built 1796105645 (unix time), source at git ce6a8d96e4.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Cabinet cut list names rails R1, R2... like the plate drawing (2186-cutlist-rail-marks) | Cabinet | 1366x768 | pass | - | 1 |
| Cabinet cut list names rails R1, R2... like the plate drawing (2186-cutlist-rail-marks) | Cabinet | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
