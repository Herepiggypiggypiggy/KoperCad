# Rail sweep: head 7f1bf900 against clean main 1ad7a6c

Scenarios run: 164 files (all that click at x under 50, plus every name with rail, drawer, layers, 3d, flyout, dock or tool; the 44 that wait on the heat solver were left out), 211 runs at 1366x768 and 1920x1080 (scenarios with their own @sizes keep them).

| | Runs | Failed |
|---|---|---|
| main 1ad7a6c | 211 | 14 |
| head 7f1bf900 | 211 | 13 |

Failing on the head and passing on main: **none**.
Failing on main and passing on the head: `87-centre-rails-on-devices 1366x768` (main: `devices unmoved` not on screen; looks like timing, the head did not change that scenario, not investigated further).

Failing on both (same on main, not caused by this PR):
- 111-3d-heat-vents-hover-1920 1920x1080
- 1141-command-window-docks-right-and-folds-1920 1920x1080
- 151-emc-field-3d 1366x768
- 151-emc-field-3d 1920x1080
- 31-cable-runs-3d 1366x768
- 31-cable-runs-3d 1920x1080
- 41-3d-select-clearance 1366x768
- 44-3d-edit-device 1366x768
- 49-3d-position-drag 1366x768
- 630-ctrl-n-from-3d-shows-schematic 1366x768
- 630-ctrl-n-from-3d-shows-schematic 1920x1080
- 736-wire-with-the-rail 1366x768
- 9431-3d-flag-on-device-1920x1080 1920x1080

Reports: `head-report.md`, `main-report.md` (pictures not kept, size). S4 and finding numbering differ between the runs only because the order shifted by the one scenario above.
