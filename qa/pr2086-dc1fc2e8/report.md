# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/kopercad/target/debug/kopercad`, built 1796123478 (unix time), source at git dc1fc2e89f.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Issues list: a duplicate-tag row selects both symbols, chips are plural-correct (2086-issues-duplicate-tag-selects-both) | Schematic | 1366x768 | pass | - | 2 |
| Issues list: a duplicate-tag row selects both symbols, chips are plural-correct (2086-issues-duplicate-tag-selects-both) | Schematic | 1920x1080 | pass | - | 2 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
