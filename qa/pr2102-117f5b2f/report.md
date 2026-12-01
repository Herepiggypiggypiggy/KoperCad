# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 4 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target-shared/debug/kopercad`, built 1796130388 (unix time), source at git 117f5b2fce.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Place macro shows what to connect, in the open (20106-place-macro-shows-what-to-connect) | Macros | 1366x768 | pass | - | 1 |
| Place macro shows what to connect, in the open (20106-place-macro-shows-what-to-connect) | Macros | 1920x1080 | pass | - | 1 |
| The Placed ... line stays on the bar when the parts card appears (20103-macro-placed-line-stays-with-parts-card) | Schematic | 1366x768 | pass | - | 1 |
| The Placed ... line stays on the bar when the parts card appears (20103-macro-placed-line-stays-with-parts-card) | Schematic | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
