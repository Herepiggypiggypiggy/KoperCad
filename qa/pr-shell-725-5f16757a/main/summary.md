**QA gate: FAIL** (4 run(s), 3 failed, 3 blocking finding(s))

| Scenario | 1366x768 | 1920x1080 |
|---|---|---|
| 20921-touch-density-top-bar-keeps-help | FAIL F-001 F-002 | - |
| 20922-touch-density-top-bar-keeps-help-1920 | - | pass |
| 725-menu-trim | FAIL F-003 | FAIL F-004 |

Blocking findings:

- F-001 S3 (Shell, 1366x768): `Simulate` is on screen
- F-003 S3 (Layout, 1366x768): `Section plane` is on screen
- F-004 S3 (Layout, 1920x1080): `Section plane` is on screen
