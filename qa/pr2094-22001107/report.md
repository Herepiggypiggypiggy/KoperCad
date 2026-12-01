# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 4 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796127219 (unix time), source at git 2200110719.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Long status messages are cut at the first clause; Show in... is greyed with nothing selected; the shortcut sheet stays inside the window (20910-shell-status-cut-and-show-in-grey) | Shell | 1366x768 | pass | - | 3 |
| Long status messages are cut at the first clause; Show in... is greyed with nothing selected; the shortcut sheet stays inside the window (20910-shell-status-cut-and-show-in-grey) | Shell | 1920x1080 | pass | - | 3 |
| Recovering a damaged project can be found (37-recover-discoverable) | Start | 1366x768 | pass | - | 5 |
| Recovering a damaged project can be found (37-recover-discoverable) | Start | 1920x1080 | pass | - | 5 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
