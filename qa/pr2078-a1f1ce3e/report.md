# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 13 run(s): 13 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796117622 (unix time), source at git a1f1ce3e5d.

App: 1920.0x1080.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| 3D Heat vents (1920): the row under the pointer marks its opening (111-3d-heat-vents-hover-1920) | 3D | 1920x1080 | pass | - | 3 |
| A command window opens docked in the right strip, folds up to its title, unfolds, and Escape closes it (1920x1080) (1141-command-window-docks-right-and-folds-1920) | Windows | 1920x1080 | pass | - | 4 |
| 3D view: EMC view with the magnetic field estimate on the plate (151-emc-field-3d) | 3D | 1366x768 | pass | - | 2 |
| 3D view: EMC view with the magnetic field estimate on the plate (151-emc-field-3d) | 3D | 1920x1080 | pass | - | 2 |
| Cable runs in 3D: Wire runs list, Run card, lit path (31-cable-runs-3d) | 3D | 1366x768 | pass | - | 4 |
| Cable runs in 3D: Wire runs list, Run card, lit path (31-cable-runs-3d) | 3D | 1920x1080 | pass | - | 4 |
| 3D view: front view, select a device, dimensions and clearance zone (41-3d-select-clearance) | 3D | 1366x768 | pass | - | 1 |
| 3D view: select a device, nudge, rotate, undo (44-3d-edit-device) | 3D | 1366x768 | pass | - | 4 |
| 3D view: type a position, then drag a device across the plate, undo both (49-3d-position-drag) | 3D | 1366x768 | pass | - | 3 |
| New project from the 3D workspace shows the 3D set-up prompt for the empty cabinet (630-ctrl-n-from-3d-shows-schematic) | Workspaces | 1366x768 | pass | - | 1 |
| New project from the 3D workspace shows the 3D set-up prompt for the empty cabinet (630-ctrl-n-from-3d-shows-schematic) | Workspaces | 1920x1080 | pass | - | 1 |
| A wire under way: the tool rail stays put and Select still works (736-wire-with-the-rail) | Schematic | 1366x768 | pass | - | 4 |
| 3D view: device problem and refused copy are triangles (1920x1080) (9431-3d-flag-on-device-1920x1080) | 3D | 1920x1080 | pass | - | 4 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
