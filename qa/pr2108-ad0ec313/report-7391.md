# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 3 run(s): 3 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796132174 (unix time), source at git f2edb9c04f.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Help popups open: the ? in Standards check opens its text and it fits the window (7391-help-popups-open) | Windows | 1366x768 | pass | - | 1 |
| Menus stay open while the heat run goes (7391-menus-while-heat-runs) | Menus | 1366x768 | pass | - | 3 |
| Help popups open: the ? in Standards check opens its text and it fits the window (7391b-help-popups-open-1920) | Windows | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
