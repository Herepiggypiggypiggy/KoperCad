# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796172771 (unix time), source at git dedb299081.

App: 1920.0x1080.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| 3D Heat: pinned probes, plot along a line and air volume numbers (1866-heat-probes-line-numbers-1920) | 3D | 1920x1080 | pass | - | 3 |
| 3D Heat: pinned probes, plot along a line and air volume numbers (1866-heat-probes-line-numbers) | 3D | 1366x768 | pass | - | 3 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
