**QA gate: FAIL** (8 run(s), 2 failed, 2 blocking finding(s))

| Scenario | 1366x768 | 1920x1080 |
|---|---|---|
| 20165-coil-centre-click-1366x768 | FAIL F-001 | - |
| 20166-coil-centre-click-1920x1080 | - | FAIL F-002 |
| 20167-place-list-3p-on-grid | pass | pass |
| 20168-macro-on-grid-1366x768 | pass | - |
| 20169-macro-on-grid-1920x1080 | - | pass |
| 20170-contents-count-1366x768 | pass | - |
| 20171-contents-count-1920x1080 | - | pass |

Blocking findings:

- F-001 S3 (Schematic, 1366x768): `Contactor coil` not on screen
- F-002 S3 (Schematic, 1920x1080): `Contactor coil` not on screen
