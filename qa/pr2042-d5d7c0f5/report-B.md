# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 6 run(s): 6 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796077265 (unix time), source at git d5d7c0f555.

> **WARNING: the program is older than the newest source file by 678 s, it was built before the latest change** The pictures may not show the current code.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Parts window: Get CAD from TraceParts shows its waiting state with steps (1799-traceparts-get-cad) | Parts | 1366x768 | pass | - | 2 |
| Parts window: Get CAD from TraceParts shows its waiting state with steps (1799-traceparts-get-cad) | Parts | 1920x1080 | pass | - | 2 |
| Parts: Esc clears the search first, then closes; Draw menu lists Custom device (186710-parts-esc-search-and-custom-device-menu) | Parts | 1366x768 | pass | - | 2 |
| Part picker takes a part number typed straight after Choose (621-part-picker-takes-typing) | Parts | 1366x768 | pass | - | 1 |
| Parts window: Use for selected device is primary only with a device selected (1584-parts-window-primary-button) | Parts | 1366x768 | pass | - | 3 |
| Parts window: Use for selected device is primary only with a device selected (1584-parts-window-primary-button) | Parts | 1920x1080 | pass | - | 3 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
