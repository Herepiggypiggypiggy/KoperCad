# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 4 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target-shared/debug/kopercad`, built 1796067017 (unix time), source at git 3b1519ed78.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Place all after clearing the plate keeps breakers above relays above terminals (20100-place-all-zones-after-clearing) | Cabinet | 1366x768 | pass | - | 2 |
| Place all after clearing the plate keeps breakers above relays above terminals (20100-place-all-zones-after-clearing) | Cabinet | 1920x1080 | pass | - | 2 |
| Add DIN rail and Add duct never land on devices and say when there is no room (20101-add-rail-and-duct-free-spot) | Cabinet | 1366x768 | pass | - | 4 |
| Add DIN rail and Add duct never land on devices and say when there is no room (20101-add-rail-and-duct-free-spot) | Cabinet | 1920x1080 | pass | - | 4 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
