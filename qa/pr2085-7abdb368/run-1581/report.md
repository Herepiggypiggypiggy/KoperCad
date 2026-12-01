# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 4 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/kopercad/target/debug/kopercad`, built 1796122912 (unix time), source at git 7abdb368 (built from 23198e08, whose source files are identical to 7abdb368; only evidence and handoff files differ).

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Assign parts to all devices never gives a drive a power supply (1581-assign-all-never-matches-wrong-kind) | Parts | 1366x768 | pass | - | 2 |
| Assign parts to all devices never gives a drive a power supply (1581-assign-all-never-matches-wrong-kind) | Parts | 1920x1080 | pass | - | 2 |
| Controller panel: a virtual radio drives the receiver of a two-speed hoist (1581-controller-live-radio-hoist) | Live | 1366x768 | pass | - | 5 |
| Controller panel: a virtual radio drives the receiver of a two-speed hoist (1920) (1581b-controller-live-radio-hoist-1920) | Live | 1920x1080 | pass | - | 5 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
