# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 4 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target/debug/kopercad`, built 1796137785 (unix time), source at git f4598a167e.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Place macro: every symbol of the placed macro sits on the grid, inside the frame (20168-macro-on-grid-1366x768) | Schematic | 1366x768 | pass | - | 1 |
| Place macro: every symbol of the placed macro sits on the grid, inside the frame (20169-macro-on-grid-1920x1080) | Schematic | 1920x1080 | pass | - | 1 |
| Place list on an empty page lands inside the frame, three poles, on the grid (20174-place-list-inside-frame) | Schematic | 1366x768 | pass | - | 2 |
| Place list on an empty page lands inside the frame, three poles, on the grid (20174-place-list-inside-frame) | Schematic | 1920x1080 | pass | - | 2 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
