**QA gate: FAIL** (4 run(s), 4 failed, 4 blocking finding(s))

| Scenario | 1366x768 | 1920x1080 |
|---|---|---|
| 20168-macro-on-grid-1366x768 | FAIL F-001 | - |
| 20169-macro-on-grid-1920x1080 | - | FAIL F-002 |
| 20174-place-list-inside-frame | FAIL F-003 | FAIL F-004 |

Blocking findings:

- F-001 S3 (Schematic, 1366x768): `off grid: 0, symbols: 11, grid 4 mm, outside frame: 0` not in the project data
- F-002 S3 (Schematic, 1920x1080): `off grid: 0, symbols: 11, grid 4 mm, outside frame: 0` not in the project data
- F-003 S3 (Schematic, 1366x768): `off grid: 0, symbols: 2, grid 4 mm, outside frame: 0` not in the project data
- F-004 S3 (Schematic, 1920x1080): `off grid: 0, symbols: 2, grid 4 mm, outside frame: 0` not in the project data
