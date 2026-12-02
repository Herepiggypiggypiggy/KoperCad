# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796161136 (unix time), source at git 8fd0bacbe3.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Heat: the shell material chosen in Vents and fans is still there after save and reopen (2054-heat-shell-settings-survive-reopen) | Heat | 1366x768 | pass | - | 2 |
| Heat: the shell material chosen in Vents and fans is still there after save and reopen (2054-heat-shell-settings-survive-reopen) | Heat | 1920x1080 | pass | - | 2 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
