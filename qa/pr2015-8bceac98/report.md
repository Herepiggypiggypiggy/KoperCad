# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 5 run(s): 5 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/tgt/debug/kopercad`, built 1796057645 (unix time), source at git 8bceac9861.

> **WARNING: the program is older than the newest source file by 64 s, it was built before the latest change** The pictures may not show the current code.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Preferences docked beside the Inspector: every section and Done in view, Esc closes (1366x768) (2492-prefs-docked-inspector) | Layout | 1366x768 | pass | - | 1 |
| Esc closes the Place rules panel and the plate card; a letter used twice is flagged (2493-cabinet-esc-cards) | Cabinet | 1366x768 | pass | - | 3 |
| Esc closes the Place rules panel and the plate card; a letter used twice is flagged (2493-cabinet-esc-cards) | Cabinet | 1920x1080 | pass | - | 3 |
| Esc closes the Project rules panel (2494-project-rules-esc) | Layout | 1366x768 | pass | - | 1 |
| Esc closes the Project rules panel (2494-project-rules-esc) | Layout | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
