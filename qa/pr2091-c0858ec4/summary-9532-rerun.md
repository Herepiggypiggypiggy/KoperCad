**QA gate: FAIL** (3 run(s), 1 failed, 5 blocking finding(s))

| Scenario | 1366x768 | 1920x1080 |
|---|---|---|
| 1581-controller-live-radio-hoist | FAIL F-001 F-002 F-003 F-004 F-005 F-006 F-007 | - |
| 9532-commissioning-failed-import-job-flag | pass | pass |

Blocking findings:

- F-001 S3 (Live, 1366x768): `Signals (2 of 15 high)` not on screen
- F-002 S3 (Live, 1366x768): `Signals (4 of 15 high)` not on screen
- F-004 S3 (Live, 1366x768): `Signals (2 of 15 high)` not on screen
- F-005 S3 (Live, 1366x768): `Pressed` not on screen
- F-006 S3 (Live, 1366x768): `Signals (0 of 15 high)` not on screen
