# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 5 run(s): 5 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/ctarget/debug/kopercad`, built 1796218017 (unix time), source at git a4a3bde4d3.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| R makes the wire turn the other way out of a pin (21281-r-flips-the-elbow-out-of-a-pin) | Schematic | 1366x768 | pass | - | 1 |
| R makes the wire turn the other way out of a pin (1920) (21282-r-flips-the-elbow-out-of-a-pin-1920) | Schematic | 1920x1080 | pass | - | 1 |
| Properties of the selection opens docked right, folds and unfolds (1366x768) (1145-selection-sheet-docks-and-folds) | Windows | 1366x768 | pass | - | 3 |
| Inspector: selecting a device keeps the sheet and the title block clear, and Properties opens below the menu bar (17-inspector-sheet-cover) | Schematic | 1366x768 | pass | - | 4 |
| Pages: new page after this sorts in place, structure filter, Properties refuses a dot (20160-pages-and-coil-click) | Schematic | 1366x768 | pass | - | 6 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
