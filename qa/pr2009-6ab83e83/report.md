# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 6 run(s): 6 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/kopercad/target/debug/kopercad`, built 1796072651 (unix time), source at git 6ab83e8330.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Enclosures window: stainless and outdoor types with wall and IP, nothing clipped (2009a-enclosures-window-types) | Cabinet | 1366x768 | pass | - | 3 |
| Enclosures window: stainless and outdoor types with wall and IP, nothing clipped (2009a-enclosures-window-types) | Cabinet | 1920x1080 | pass | - | 3 |
| Place all: devices that fit no plate move to a new cabinet, one undo puts them back (2009b-place-all-move-to-new-cabinet) | Cabinet | 1366x768 | pass | - | 5 |
| Place all: devices that fit no plate move to a new cabinet, one undo puts them back (2009b-place-all-move-to-new-cabinet) | Cabinet | 1920x1080 | pass | - | 5 |
| New cabinet window lists the enclosure types you added, with IP in the title (2009c-new-cabinet-lists-your-types) | Cabinet | 1366x768 | pass | - | 1 |
| New cabinet window lists the enclosure types you added, with IP in the title (2009c-new-cabinet-lists-your-types) | Cabinet | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
