**QA gate: FAIL** (12 run(s), 1 failed, 1 blocking finding(s))

| Scenario | 1366x768 | 1920x1080 |
|---|---|---|
| 09-safety-sheets | pass | pass |
| 20163-nfpa-symbols | pass | pass |
| 49-handover-safety-files | pass | pass |
| 70-safety-plc-network-symbols | pass | FAIL F-002 |
| 91070-safety-window-keeps-out-of-range-values | pass | pass |
| 91071-safety-functions-chips-wrap | pass | pass |

Blocking findings:

- F-002 S3 (Schematic, 1920x1080): `iec/safety/light_curtain_rx` not in the project data
