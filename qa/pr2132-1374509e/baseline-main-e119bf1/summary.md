**QA gate: FAIL** (4 run(s), 2 failed, 4 blocking finding(s))

| Scenario | 1366x768 | 1920x1080 |
|---|---|---|
| 20181-preferences-hidden-segment-fits-1366x768 | pass | - |
| 20183-preferences-hidden-segment-fits-1920x1080 | - | pass |
| 20182-show-in-cabinet-unplaced-stays-put | FAIL F-003 F-004 | FAIL F-005 F-006 |

Blocking findings:

- F-003 S3 (Schematic, 1366x768): `Schematic` not in the project data
- F-004 S3 (Schematic, 1366x768): `Cabinet` is in the project data
- F-005 S3 (Schematic, 1920x1080): `Schematic` not in the project data
- F-006 S3 (Schematic, 1920x1080): `Cabinet` is in the project data
