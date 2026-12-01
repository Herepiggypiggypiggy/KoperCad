# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 4 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target-shared/debug/kopercad`, built 1796100052 (unix time), source at git 297a920536.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| 3D: the ground grid is under the cabinet and the Layers row switches it (2910-3d-ground-grid) | 3D | 1366x768 | pass | - | 4 |
| 3D: the ground grid is under the cabinet and the Layers row switches it (2910-3d-ground-grid) | 3D | 1920x1080 | pass | - | 4 |
| Preferences: the 3D view page holds quality, lens, first view, unit and what is on at start (2911-3d-settings-page) | 3D | 1366x768 | pass | - | 2 |
| Preferences: the 3D view page holds quality, lens, first view, unit and what is on at start (2911-3d-settings-page) | 3D | 1920x1080 | pass | - | 2 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
