# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 6 run(s): 6 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/tgt/debug/kopercad`, built 1796144127 (unix time), source at git afa764d661.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Live Operate hold stays pressed while the card text changes and the pointer drifts (2925-live-operate-hold-stays-pressed) | Simulate | 1366x768 | pass | - | 2 |
| Live Operate hold stays pressed while the card text changes and the pointer drifts (2925b-live-operate-hold-stays-pressed-1920) | Simulate | 1920x1080 | pass | - | 2 |
| Drive run at 1920: the radio steps drive the frequency drive and the motor, the drawn end limit stops the axis (611-drive-run-1920) | Simulate | 1920x1080 | pass | - | 6 |
| Drive run: the radio steps drive the frequency drive and the motor, the drawn end limit stops the axis (611-drive-run) | Simulate | 1366x768 | pass | - | 6 |
| Drive run shows the travel brake, the wind and the stop distance of an axis (1790-travel-brake-wind) | Simulate | 1366x768 | pass | - | 3 |
| Drive run at 1920 shows the travel brake, the wind and the stop distance of an axis (1790b-travel-brake-wind-1920) | Simulate | 1920x1080 | pass | - | 3 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
