# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target/debug/kopercad`, built 1796058438 (unix time), source at git 6e24f3bde7.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Schematic: EMC net classes (wire colours, tags, legend, wire card, set class), dark and light (154-emc-net-classes-schematic) | Schematic | 1366x768 | pass | - | 6 |
| Schematic (1920x1080): EMC net classes (wire colours, tags, legend, wire card, set class), dark and light (155-emc-net-classes-schematic-1920) | Schematic | 1920x1080 | pass | - | 6 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
