# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/ct/debug/kopercad`, built 1796102786 (unix time), source at git be9058c5ee.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| PDF with a 3D picture of the cabinet written (186853-pdf-3d-cabinet-picture) | Reports | 1366x768 | pass | - | 3 |
| PDF with a 3D picture of the cabinet written (186853-pdf-3d-cabinet-picture) | Reports | 1920x1080 | pass | - | 3 |

## Files kept

Exports the run wrote, copied next to this report:

- `files/186853-pdf-3d-cabinet-picture-1366x768-Motor_starter__example_.pdf`
- `files/186853-pdf-3d-cabinet-picture-1920x1080-Motor_starter__example_.pdf`

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
