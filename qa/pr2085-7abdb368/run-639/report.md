# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/kopercad/target/debug/kopercad`, built 1796122912 (unix time), source at git 7abdb368 (built from 23198e08, whose source files are identical to 7abdb368; only evidence and handoff files differ).

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Parts folder import report names rows left out, bad sizes and an odd order number (639-parts-import-report-left-out) | Parts | 1366x768 | pass | - | 1 |
| Parts folder import report names rows left out, bad sizes and an odd order number (639-parts-import-report-left-out) | Parts | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
