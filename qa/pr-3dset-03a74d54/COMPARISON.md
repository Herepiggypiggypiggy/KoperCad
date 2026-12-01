# #2060: sweep on head against clean main

**Source:** `03a74d54` (HEAD.txt). The sweep ran on a build of `65dda09` (main `19f426c` merged in, plus the unit tests); `03a74d54` adds only a one-line note in the Preferences page and scenario steps, and 2910 and 2911 were rerun after that change (pass at both sizes). **Baseline:** clean main `19f426c`, built in its own worktree, run with the same scenario files.

**Which scenarios:** every scenario that is `@area 3D`, opens the 3D workspace (`click_text 3D`), mentions Preferences, or is `@area Search` / a command-search or palette one, minus the `@slow` ones: 258 files, 411 runs (a file runs at its own `@sizes`, else 1366x768 and 1920x1080). Not run: the 10 `@slow` sweeps (every command, every lesson), so the 3D lessons are not covered here. 7670 does not exist in the repository; 7600 to 7606, 7640 and 7660 and 2840 are in the set. Four runs went at the same time on four cores (software Vulkan, no GPU), which is why a few Heat steps run late.

## Verdict

- 352 runs pass on both. No scenario that passes on main fails on head for a reason in this change.
- 3 runs passed on main and failed on head, all `step failed: click_text Quick` (the Heat settings button, still on its way when the step ran) at 1920x1080: `1814-3d-vents-air-in-equals-air-out`, `1942-3d-heat-fan-inside-quick-run`, `200-3d-vents-card-with-grille`. The same step fails on main in other runs of this sweep (for example `1810 @ 1920x1080` on main). I reran the three on head alone, nothing else running, at both sizes: all six runs pass (`rerun-head-*-report.md`). So they are load timing of the Heat panel, not the grid or the page; I did not edit any scenario.
- 5 runs fail on main and pass on head: the four runs of my new scenarios (they do not exist on main) and `1631-sim-status-chip @ 1920x1080` (a main-side timing failure).
- 51 runs fail on both, 50 with the same findings (the Heat and EMC scenarios that wait for a solver and the cable and duct run-card ones). The one with different findings, `1810 @ 1920x1080`, fails on main at `click_text Quick` and on head at "`white-hot` not on screen" plus a layout note; the 1366x768 run of it fails the same way on both. These failures are not new; I did not touch them.
- The ground grid is on by default and nothing in the sweep moved: no hit-test, click-target or `expect_shots_differ` step changed result.

## Frame cost of the grid (scenario 2912, example cabinet fixture, 1366x768, software rendering)

| | standing, whole frame mean / p95 | panning, whole frame mean / p95 |
|---|---|---|
| grid on | 20.3 / 22.6 ms | 25.6 / 30.0 ms |
| grid off | 23.2 / 28.9 ms | 27.4 / 34.9 ms |

The grid is about 1,400 line points in a few overlay batches; the on and off figures are within run-to-run noise on a machine without a GPU (grid on was not slower). `report-2912-frame-cost.md` has the full lines.

## "in" is a display conversion

The inch and centimetre readings are the mm model divided by 25.4 or 10 at the point of display (Dimensions lines, the Measure readout, the drag gap card). The project, files and the typed boxes stay in mm; the Preferences page says "Wire and heat texts stay in mm." under the choice.

## Counts and lists
Scenario runs compared: 411 (a run is one scenario at one size).
- Pass on both: 352
- Pass on main, fail on head (regressions): 3
- Fail on main, pass on head: 5
- Fail on both: 51 (same findings on both: 50)

## Passes on main, fails on head

- `1814-3d-vents-air-in-equals-air-out @ 1920x1080`: fail; findings: step failed: click_text Quick
- `1942-3d-heat-fan-inside-quick-run @ 1920x1080`: fail; findings: step failed: click_text Quick
- `200-3d-vents-card-with-grille @ 1920x1080`: fail; findings: step failed: click_text Quick

## Fails on main, passes on head

- `1631-sim-status-chip @ 1920x1080`
- `2910-3d-ground-grid @ 1366x768`
- `2910-3d-ground-grid @ 1920x1080`
- `2911-3d-settings-page @ 1366x768`
- `2911-3d-settings-page @ 1920x1080`

## Fails on both

- `111-3d-heat-vents-hover-1920 @ 1920x1080` (same findings)
- `135-3d-cooler-layout-button @ 1366x768` (same findings)
- `135b-3d-cooler-layout-button-1920 @ 1920x1080` (same findings)
- `151-emc-field-3d @ 1366x768` (same findings)
- `151-emc-field-3d @ 1920x1080` (same findings)
- `1602-3d-heat-cloud-and-slice-solids @ 1920x1080` (same findings)
- `1810-3d-heat-cloud-same-from-every-angle @ 1366x768` (same findings)
- `1810-3d-heat-cloud-same-from-every-angle @ 1920x1080` (findings differ)
- `1860-heat-door-seal-filter-mat @ 1920x1080` (same findings)
- `1866-heat-probes-line-numbers @ 1366x768` (same findings)
- `1866-heat-probes-line-numbers-1920 @ 1920x1080` (same findings)
- `19691-3d-heat-shell-result @ 1366x768` (same findings)
- `270-3d-heat-strip-two-layer-rows-short-window @ 1280x688` (same findings)
- `31-cable-runs-3d @ 1366x768` (same findings)
- `31-cable-runs-3d @ 1920x1080` (same findings)
- `34-duct-runs @ 1366x768` (same findings)
- `34-duct-runs @ 1920x1080` (same findings)
- `36-run-card-checks-fixture @ 1366x768` (same findings)
- `36-run-card-checks-fixture @ 1920x1080` (same findings)
- `37-run-card-checks-1920 @ 1366x768` (same findings)
- `37-run-card-checks-1920 @ 1920x1080` (same findings)
- `38-run-card-checks-1366x600 @ 1366x768` (same findings)
- `38-run-card-checks-1366x600 @ 1920x1080` (same findings)
- `41-3d-select-clearance @ 1366x768` (same findings)
- `420-emc-fixit-cable-card-preview-light @ 1366x768` (same findings)
- `421-emc-fixit-cable-card-preview-light-1920 @ 1920x1080` (same findings)
- `44-3d-edit-device @ 1366x768` (same findings)
- `452-emc-fixit-keep-clear-light @ 1366x768` (same findings)
- `452-emc-fixit-keep-clear-light @ 1920x1080` (same findings)
- `461-emc-fixit-move-device-light @ 1366x768` (same findings)
- `461-emc-fixit-move-device-light @ 1920x1080` (same findings)
- `471-emc-fixit-move-out-of-field-light @ 1366x768` (same findings)
- `471-emc-fixit-move-out-of-field-light @ 1920x1080` (same findings)
- `49-3d-position-drag @ 1366x768` (same findings)
- `55-cable-cross-cabinet @ 1366x768` (same findings)
- `56-cable-cross-cabinet-1920 @ 1920x1080` (same findings)
- `630-ctrl-n-from-3d-shows-schematic @ 1366x768` (same findings)
- `630-ctrl-n-from-3d-shows-schematic @ 1920x1080` (same findings)
- `7433-help-popup-scroll-1366x768 @ 1366x768` (same findings)
- `7434-help-popup-scroll-1920x1080 @ 1920x1080` (same findings)
- `75-3d-heat-vents @ 1366x768` (same findings)
- `75-3d-heat-vents @ 1920x1080` (same findings)
- `9431-3d-flag-on-device-1920x1080 @ 1920x1080` (same findings)
- `9521-cooling-enclosure-record-missing-depth @ 1366x768` (same findings)
- `9521-cooling-enclosure-record-missing-depth @ 1920x1080` (same findings)
- `98-thin-fan-warning @ 1366x768` (same findings)
- `98-thin-fan-warning @ 1920x1080` (same findings)
- `9860-command-search-greyed-says-why @ 1366x768` (same findings)
- `9860-command-search-greyed-says-why @ 1920x1080` (same findings)
- `9871-export-centre-without-project @ 1366x768` (same findings)
- `9871-export-centre-without-project @ 1920x1080` (same findings)
