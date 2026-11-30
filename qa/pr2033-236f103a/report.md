# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 8 run(s): 8 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796070706 (unix time), source at git 236f103ab2.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Place palette: a symbol just placed leads the empty field under Recent (186712-place-palette-recents-lead) | Schematic | 1366x768 | pass | - | 1 |
| Place palette: a symbol just placed leads the empty field under Recent (186712-place-palette-recents-lead) | Schematic | 1920x1080 | pass | - | 1 |
| DXF background: a file that is not a DXF says so in plain words (186713-dxf-not-a-dxf-says-so) | Import | 1366x768 | pass | - | 1 |
| DXF background: a file that is not a DXF says so in plain words (186713-dxf-not-a-dxf-says-so) | Import | 1920x1080 | pass | - | 1 |
| Edit menu: Undo names the step it takes back (186714-edit-menu-names-the-step) | Schematic | 1366x768 | pass | - | 1 |
| Edit menu: Undo names the step it takes back (186714-edit-menu-names-the-step) | Schematic | 1920x1080 | pass | - | 1 |
| Q with no project open says to open a project (186715-q-on-start-screen-says-why) | Schematic | 1366x768 | pass | - | 1 |
| Q with no project open says to open a project (186715-q-on-start-screen-says-why) | Schematic | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.

Run on the head above, 1366x768 and 1920x1080: 186712, 186713, 186714, 186715, 8 runs, 0 failed, check_layout clean. Clear removing My symbols is covered by the unit test choosing_a_folder_puts_its_symbols_in_the_insert_catalog_and_clearing_takes_them_out. Pictures: /mnt/project-files/qa/pr2033-236f103a/shots.
