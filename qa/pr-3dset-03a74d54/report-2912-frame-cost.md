# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 1 run(s): 1 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target-shared/debug/kopercad`, built 1796100644 (unix time), source at git 65dda09471.

> **WARNING: the program is older than the newest source file by 2965 s, it was built before the latest change** The pictures may not show the current code.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| 3D: frame cost of the ground grid, on against off, standing and panning (2912-3d-ground-grid-frame-cost) | 3D | 1366x768 | pass | - | 0 |

## Measurements

| Scenario | Step | Result |
|---|---|---|
| 2912-3d-ground-grid-frame-cost @ 1366x768 | frame_stats none 120 | frame_stats none, 120 frames: UI pass 11.0 ms mean, 10.8 median, 12.1 p95, 14.8 worst; whole frame 20.3 mean, 19.8 median, 22.6 p95, 32.7 worst (ms) |
| 2912-3d-ground-grid-frame-cost @ 1366x768 | frame_stats pan 120 | frame_stats pan, 120 frames: UI pass 12.0 ms mean, 11.5 median, 15.5 p95, 22.5 worst; whole frame 25.6 mean, 24.9 median, 30.0 p95, 40.2 worst (ms) |
| 2912-3d-ground-grid-frame-cost @ 1366x768 | frame_stats none 120 | frame_stats none, 120 frames: UI pass 12.4 ms mean, 12.1 median, 15.9 p95, 22.6 worst; whole frame 23.2 mean, 22.7 median, 28.9 p95, 35.4 worst (ms) |
| 2912-3d-ground-grid-frame-cost @ 1366x768 | frame_stats pan 120 | frame_stats pan, 120 frames: UI pass 13.1 ms mean, 12.7 median, 18.0 p95, 21.5 worst; whole frame 27.4 mean, 27.0 median, 34.9 p95, 38.1 worst (ms) |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
