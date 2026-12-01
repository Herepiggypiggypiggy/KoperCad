# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796127159 (unix time), source at git 847f545871.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| A wire under way: the tool rail stays put and Select still works (736-wire-with-the-rail) | Schematic | 1366x768 | pass | - | 4 |
| A wire in progress is cancelled by Esc or right click (790-wire-cancel-by-esc-and-right-click) | Schematic | 1366x768 | pass | - | 4 |
