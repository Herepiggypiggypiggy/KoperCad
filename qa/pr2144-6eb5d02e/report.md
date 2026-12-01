# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 6 run(s): 6 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/ctarget/debug/kopercad`, built 1796158399 (unix time), source at git 6eb5d02e35.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Bridging terminals 4 and 6 over 5 is refused with the reason (21221-bridge-over-terminal-refused) | Terminals | 1366x768 | pass | - | 3 |
| Terminal-strips lesson bridges the neighbouring 0 V terminals 5 and 6 (21222-lesson-bridge-5-and-6) | Learn | 1366x768 | pass | - | 3 |
| Terminal-strips lesson bridges the neighbouring 0 V terminals 5 and 6 (21222-lesson-bridge-5-and-6) | Learn | 1920x1080 | pass | - | 3 |
| Bridging terminals 4 and 6 over 5 is refused with the reason, 1920 (21223-bridge-over-terminal-refused-1920) | Terminals | 1920x1080 | pass | - | 3 |
| A refused bridge leaves the lesson step open (21224-refused-bridge-keeps-the-lesson-step-open) | Terminals | 1366x768 | pass | - | 3 |
| A refused bridge leaves the lesson step open (21225-refused-bridge-keeps-the-lesson-step-open-1920) | Terminals | 1920x1080 | pass | - | 3 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
