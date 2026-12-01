# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796141218 (unix time), source at git 2e45d0a191.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Place rules: Edit as text with partial or empty text keeps the other values, é keeps focus (187101-place-rules-text-partial-keeps-values) | Cabinet | 1366x768 | pass | - | 4 |
| Place rules: Edit as text with partial or empty text keeps the other values, é keeps focus (187101-place-rules-text-partial-keeps-values) | Cabinet | 1920x1080 | pass | - | 4 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
