**QA gate: FAIL** (4 run(s), 3 failed, 3 blocking finding(s))

| Scenario | 1366x768 | 1920x1080 |
|---|---|---|
| 20172-macro-all-on-grid-1366x768 | FAIL F-001 | - |
| 20173-macro-all-on-grid-1920x1080 | - | FAIL F-002 |
| 20174-place-list-inside-frame | pass | FAIL F-003 |

Blocking findings:

- F-001 S3 (Schematic, 1366x768): `off grid: 0, symbols: 11, grid 4 mm, outside frame: 0` not in the project data
- F-002 S3 (Schematic, 1920x1080): `off grid: 0, symbols: 11, grid 4 mm, outside frame: 0` not in the project data
- F-003 S3 (Schematic, 1920x1080): `off grid: 0, symbols: 2, grid 4 mm, outside frame: 0` not in the project data
