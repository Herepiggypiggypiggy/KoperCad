# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/tgt/debug/kopercad`, built 1796062682 (unix time), source at git 116b8f7f8d.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Devices drawer stays open and docked under the canvas when the window is resized (2495-drawer-resize) | Layout | 1366x768 | pass | - | 3 |
| Devices drawer stays open and docked under the canvas when the window is resized (2495-drawer-resize) | Layout | 1920x1080 | pass | - | 3 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
