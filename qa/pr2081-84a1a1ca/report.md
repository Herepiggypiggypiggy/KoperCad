# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796120607 (unix time), source at git 5de714589c.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| A wire in progress is cancelled by Esc or right click (790-wire-cancel-by-esc-and-right-click) | Schematic | 1366x768 | pass | - | 4 |
| A wire in progress is cancelled by Esc or right click (1920x1080) (790b-wire-cancel-by-esc-and-right-click-1920) | Schematic | 1920x1080 | pass | - | 4 |
