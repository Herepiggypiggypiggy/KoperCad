# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 1 run(s): 1 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-rel/release/kopercad`, built 1796143370 (unix time), source at git f705d73213.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Big lists: Commissioning checks and the Pages list show only what is in view (1905-big-lists) | Scale | 1366x768 | pass | - | 6 |

## Measurements

| Scenario | Step | Result |
|---|---|---|
| 1905-big-lists @ 1366x768 | frame_stats none 30 | frame_stats none, 30 frames: UI pass 28.2 ms mean, 28.6 median, 32.6 p95, 33.1 worst; whole frame 99.2 mean, 96.8 median, 115.5 p95, 123.4 worst (ms) |
| 1905-big-lists @ 1366x768 | frame_stats none 30 | frame_stats none, 30 frames: UI pass 71.4 ms mean, 67.9 median, 90.0 p95, 93.2 worst; whole frame 84.7 mean, 81.2 median, 103.2 p95, 105.8 worst (ms) |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
