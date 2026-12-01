**QA gate: FAIL** (10 run(s), 6 failed, 6 blocking finding(s))

| Scenario | 1366x768 | 1920x1080 |
|---|---|---|
| 1581-controller-live-radio-hoist | pass | - |
| 610-motor-frequency | FAIL F-001 | - |
| 610-motor-frequency-1920 | - | FAIL F-002 |
| 611-drive-run | FAIL F-003 | - |
| 611-drive-run-1920 | - | FAIL F-004 |
| 637-3d-move-off-by-default | FAIL F-005 | - |
| 70-safety-plc-network-symbols | pass | FAIL F-006 |
| 9532-commissioning-failed-import-job-flag | pass | pass |

Blocking findings:

- F-001 S3 (Simulate, 1366x768): `No motor` not on screen
- F-002 S3 (Simulate, 1920x1080): `No motor` not on screen
- F-003 S3 (Simulate, 1366x768): `Not a safety or compliance statement` not on screen
- F-004 S3 (Simulate, 1920x1080): `Not a safety or compliance statement` not on screen
- F-005 S3 (3D, 1366x768): `55, 210 mm` not on screen
- F-006 S3 (Schematic, 1920x1080): `iec/safety/light_curtain_rx` not in the project data
