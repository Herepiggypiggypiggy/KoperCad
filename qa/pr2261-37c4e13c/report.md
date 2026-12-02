# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/ctarget/debug/kopercad`, built 1796228705 (unix time), source at git 37c4e13cc3.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Opening a docked panel (Preferences) after drawing leaves the zoom and the drawing where they were (21601-docked-panel-keeps-the-zoom) | Schematic | 1366x768 | pass | - | 1 |
| (1920) Opening a docked panel (Preferences) after drawing leaves the zoom and the drawing where they were (21602-docked-panel-keeps-the-zoom-1920) | Schematic | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
