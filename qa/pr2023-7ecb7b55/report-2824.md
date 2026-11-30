# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target/debug/kopercad`, built 1796068731 (unix time), source at git 7ecb7b5576.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Feed right-click has Rename and Number automatically; a free wire needs no pin (2824-feed-menu-and-free-wire) | Schematic | 1366x768 | pass | - | 2 |
| Feed right-click has Rename and Number automatically; a free wire needs no pin (2824-feed-menu-and-free-wire) | Schematic | 1920x1080 | pass | - | 2 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
