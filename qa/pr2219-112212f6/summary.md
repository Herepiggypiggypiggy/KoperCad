**QA gate: FAIL** (4 run(s), 2 failed, 2 blocking finding(s))

| Scenario | 1366x768 | 1920x1080 |
|---|---|---|
| 20921-touch-density-top-bar-keeps-help | pass | - |
| 20922-touch-density-top-bar-keeps-help-1920 | - | pass |
| 725-menu-trim | FAIL F-001 | FAIL F-002 |

Blocking findings:

- F-001 S3 (Layout, 1366x768): `Section plane` is on screen
- F-002 S3 (Layout, 1920x1080): `Section plane` is on screen
