# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 8 run(s): 8 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target/debug/kopercad`, built 1796126737 (unix time), source at git 5ba5ac5422.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Coil: a click at the symbol's centre picks it (20165-coil-centre-click-1366x768) | Schematic | 1366x768 | pass | - | 2 |
| Coil: a click at the symbol's centre picks it (20166-coil-centre-click-1920x1080) | Schematic | 1920x1080 | pass | - | 2 |
| Place list: 3p from a list gives a 3-pole device on the grid (20167-place-list-3p-on-grid) | Schematic | 1366x768 | pass | - | 2 |
| Place list: 3p from a list gives a 3-pole device on the grid (20167-place-list-3p-on-grid) | Schematic | 1920x1080 | pass | - | 2 |
| Place macro: the placed macro sits on the grid (20168-macro-on-grid-1366x768) | Schematic | 1366x768 | pass | - | 1 |
| Place macro: the placed macro sits on the grid (20169-macro-on-grid-1920x1080) | Schematic | 1920x1080 | pass | - | 1 |
| Pages: the Contents row counts the generated pages (20170-contents-count-1366x768) | Schematic | 1366x768 | pass | - | 1 |
| Pages: the Contents row counts the generated pages (20171-contents-count-1920x1080) | Schematic | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
