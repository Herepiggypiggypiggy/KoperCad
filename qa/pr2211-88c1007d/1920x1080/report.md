# KoperCAD QA run

Platform linux, window sizes 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/s4/app-t`, built 1796218427 (unix time), source at git 88c1007db8.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Device table: every device as an editable table with Apply, Copy and Reload (187801-device-table-window) | Parts | 1366x768 | pass | - | 1 |
| Device table: every device as an editable table with Apply, Copy and Reload (187801-device-table-window) | Parts | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
