# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/tgt/debug/kopercad`, built 1796112484 (unix time), source at git bd9e56e62f.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Plate drawing and DXF exported twice: the second says Replaced, no numbered copy (2188-plate-export-twice-replaces) | Cabinet | 1366x768 | pass | - | 1 |
| Plate drawing and DXF exported twice: the second says Replaced, no numbered copy (2188-plate-export-twice-replaces) | Cabinet | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
