# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target-shared/debug/kopercad`, built 1796100052 (unix time), source at git 297a920536.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Preferences: the docked panel is tall enough to reach every row, and the rest scrolls (2840-preferences-panel-height) | Windows | 1366x768 | pass | - | 1 |
| Preferences: the docked panel is tall enough to reach every row, and the rest scrolls (2840-preferences-panel-height) | Windows | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
