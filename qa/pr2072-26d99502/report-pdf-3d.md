# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 4 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/ct/debug/kopercad`, built 1796110564 (unix time), source at git 26d99502ca.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| PDF with a 3D picture of the cabinet written (186853-pdf-3d-cabinet-picture) | Reports | 1366x768 | pass | - | 3 |
| PDF with a 3D picture of the cabinet written (186853-pdf-3d-cabinet-picture) | Reports | 1920x1080 | pass | - | 3 |
| PDF 3D picture: pick the view and add the door-open page (186891-pdf-3d-picture-view-and-door) | Reports | 1366x768 | pass | - | 4 |
| PDF 3D picture: pick the view and add the door-open page (186891-pdf-3d-picture-view-and-door) | Reports | 1920x1080 | pass | - | 4 |

## Files kept

Exports the run wrote, copied next to this report:

- `files/186853-pdf-3d-cabinet-picture-1366x768-Motor_starter__example_.pdf`
- `files/186853-pdf-3d-cabinet-picture-1920x1080-Motor_starter__example_.pdf`
- `files/186891-pdf-3d-picture-view-and-door-1366x768-Motor_starter__example_.pdf`
- `files/186891-pdf-3d-picture-view-and-door-1920x1080-Motor_starter__example_.pdf`

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
