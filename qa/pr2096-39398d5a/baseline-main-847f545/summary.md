**QA gate: FAIL** (8 run(s), 8 failed, 10 blocking finding(s))

| Scenario | 1366x768 | 1920x1080 |
|---|---|---|
| 20167-place-list-3p-on-grid | FAIL F-001 F-002 | FAIL F-003 F-004 |
| 20168-macro-on-grid-1366x768 | FAIL F-005 | - |
| 20169-macro-on-grid-1920x1080 | - | FAIL F-006 |
| 20170-contents-count-1366x768 | FAIL F-007 | - |
| 20171-contents-count-1920x1080 | - | FAIL F-008 |
| 20165-coil-centre-click-1366x768 | FAIL F-009 | - |
| 20166-coil-centre-click-1920x1080 | - | FAIL F-010 |

Blocking findings:

- F-001 S3 (Schematic, 1366x768): `mcb_3p` not in the project data
- F-002 S3 (Schematic, 1366x768): `off grid: 0, symbols: 2,` not in the project data
- F-003 S3 (Schematic, 1920x1080): `mcb_3p` not in the project data
- F-004 S3 (Schematic, 1920x1080): `off grid: 0, symbols: 2,` not in the project data
- F-005 S3 (Schematic, 1366x768): `off grid: 1, symbols: 11,` not in the project data
- F-006 S3 (Schematic, 1920x1080): `off grid: 1, symbols: 11,` not in the project data
- F-007 S3 (Schematic, 1366x768): `contents row says 8 pages, lists 8 sheets` not in the project data
- F-008 S3 (Schematic, 1920x1080): `contents row says 8 pages, lists 8 sheets` not in the project data
- F-009 S3 (Schematic, 1366x768): `Contactor coil` not on screen
- F-010 S3 (Schematic, 1920x1080): `Contactor coil` not on screen
