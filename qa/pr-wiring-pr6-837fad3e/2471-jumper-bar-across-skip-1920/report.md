# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 1 run(s): 1 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796104279 (unix time), source at git 837fad3ea4.

App: 1920.0x1080.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| A jumper across a skipped terminal still draws its bridge bar over the gap (1920x1080) (2471-jumper-bar-across-skip-1920) | Terminals | 1920x1080 | pass | - | 2 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
