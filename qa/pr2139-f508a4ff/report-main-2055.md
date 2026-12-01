# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796154858 (unix time), source at git 0fb03f9268.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Heat: a margin to the rated ambient says air limit, not just limit, beside a surface temperature (2055-heat-margin-names-the-air-limit) | Heat | 1366x768 | pass | - | 1 |
| Heat: a margin to the rated ambient says air limit, not just limit, beside a surface temperature (2055-heat-margin-names-the-air-limit) | Heat | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
