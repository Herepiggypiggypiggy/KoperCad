**QA gate: FAIL** (12 run(s), 5 failed, 5 blocking finding(s))

| Scenario | 1366x768 | 1920x1080 |
|---|---|---|
| 09-safety-sheets | pass | pass |
| 20163-nfpa-symbols | pass | pass |
| 49-handover-safety-files | pass | pass |
| 70-safety-plc-network-symbols | pass | FAIL F-002 |
| 91070-safety-window-keeps-out-of-range-values | FAIL F-003 F-004 | FAIL F-005 F-006 |
| 91071-safety-functions-chips-wrap | FAIL F-007 | FAIL F-008 F-009 |

Blocking findings:

- F-002 S3 (Schematic, 1920x1080): `iec/safety/light_curtain_rx` not in the project data
- F-003 S3 (Check, 1366x768): `Unsaved changes` is on screen
- F-005 S3 (Check, 1920x1080): `Unsaved changes` is on screen
- F-007 S3 (Check, 1366x768): 44 control(s) cut off by the window edge
- F-008 S3 (Check, 1920x1080): 22 control(s) cut off by the window edge
