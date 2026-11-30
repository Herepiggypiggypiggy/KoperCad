# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 7 run(s): 7 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796069037 (unix time), source at git d7fc26bf8d.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Parts: Esc clears the search first, then closes; Draw menu lists Custom device (186710-parts-esc-search-and-custom-device-menu) | Parts | 1366x768 | pass | - | 2 |
| DXF background: a window lists the entities that were not imported (186711-dxf-background-lists-skipped) | Import | 1366x768 | pass | - | 1 |
| DXF background: a window lists the entities that were not imported (186711-dxf-background-lists-skipped) | Import | 1920x1080 | pass | - | 1 |
| Place palette: a symbol just placed leads the empty field under Recent (186712-place-palette-recents-lead) | Schematic | 1366x768 | pass | - | 1 |
| Place palette: a symbol just placed leads the empty field under Recent (186712-place-palette-recents-lead) | Schematic | 1920x1080 | pass | - | 1 |
| DXF background: a file that is not a DXF says so in plain words (186713-dxf-not-a-dxf-says-so) | Import | 1366x768 | pass | - | 1 |
| DXF background: a file that is not a DXF says so in plain words (186713-dxf-not-a-dxf-says-so) | Import | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.

Run on the head above at 1366x768 and 1920x1080 (186710 at 1366x768 only): 186710, 186711, 186712, 186713, 7 runs, 0 failed, check_layout clean. Pictures are in /mnt/project-files/qa/pr2032-d7fc26bf/shots.
