# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 14 run(s): 14 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target-shared/debug/kopercad`, built 1796141560 (unix time), source at git 96ea933996.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Cabinet table: an 80 character tag does not push the other columns off the screen (20112-table-cuts-a-very-long-tag) | Cabinet | 1366x768 | pass | - | 1 |
| Cabinet table: an 80 character tag does not push the other columns off the screen (20112-table-cuts-a-very-long-tag) | Cabinet | 1920x1080 | pass | - | 1 |
| Cabinet: a plate width typed above the limit says it is limited, and a decimal comma works (20113-plate-width-limit-says-so) | Cabinet | 1366x768 | pass | - | 2 |
| Cabinet: a plate width typed above the limit says it is limited, and a decimal comma works (20114-plate-width-limit-says-so-1920) | Cabinet | 1920x1080 | pass | - | 2 |
| Recover a damaged project: the report names the cabinet whose plate was repaired (20115-recovered-copy-names-the-repaired-plate) | Cabinet | 1366x768 | pass | - | 1 |
| Recover a damaged project: the report names the cabinet whose plate was repaired (20115-recovered-copy-names-the-repaired-plate) | Cabinet | 1920x1080 | pass | - | 1 |
| Place all after clearing the plate keeps breakers above relays above terminals (20100-place-all-zones-after-clearing) | Cabinet | 1366x768 | pass | - | 2 |
| Place all after clearing the plate keeps breakers above relays above terminals (20100-place-all-zones-after-clearing) | Cabinet | 1920x1080 | pass | - | 2 |
| Add DIN rail and Add duct never land on devices and say when there is no room (20101-add-rail-and-duct-free-spot) | Cabinet | 1366x768 | pass | - | 4 |
| Add DIN rail and Add duct never land on devices and say when there is no room (20101-add-rail-and-duct-free-spot) | Cabinet | 1920x1080 | pass | - | 4 |
| All panels result does not stand next to an old Not placed line (20102-place-all-result-without-stale-not-placed) | Cabinet | 1366x768 | pass | - | 2 |
| All panels result does not stand next to an old Not placed line (20102-place-all-result-without-stale-not-placed) | Cabinet | 1920x1080 | pass | - | 2 |
| Opening Plate setup does not edit the project (20104-plate-setup-opens-without-editing) | Cabinet | 1366x768 | pass | - | 1 |
| Opening Plate setup does not edit the project (20104-plate-setup-opens-without-editing) | Cabinet | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
