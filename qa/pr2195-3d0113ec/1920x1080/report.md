# KoperCAD QA run

Platform linux, window sizes 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/s4/app-w`, built 1796211324 (unix time), source at git 3d0113ec22.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Wire size check names a part whose wire range contradicts itself (187302-wire-size-check-names-unusable-part-data) | Check | 1366x768 | pass | - | 1 |
| Wire size check names a part whose wire range contradicts itself (187302-wire-size-check-names-unusable-part-data) | Check | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
