# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target/debug/kopercad`, built 1796058809 (unix time), source at git 6e24f3bde7.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Wire production: bundle, track and end processing on the bench cut list (71-wire-production-bundles) | Reports | 1366x768 | pass | - | 2 |
| Wire production: bundle, track and end processing on the bench cut list (71-wire-production-bundles) | Reports | 1920x1080 | pass | - | 2 |

## Files kept

Exports the run wrote, copied next to this report:

- `files/71-wire-production-bundles-1366x768-Motor_starter__example__bench_cut_list.pdf`
- `files/71-wire-production-bundles-1920x1080-Motor_starter__example__bench_cut_list.pdf`

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
