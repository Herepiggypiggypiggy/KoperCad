# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796074374 (unix time), source at git 0cecb2e8e3.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Project rules: coding contactors Q gives a new contactor the letter Q (186716-letter-rule-contactor-q) | Schematic | 1366x768 | pass | - | 2 |
| Project rules: coding contactors Q gives a new contactor the letter Q (186716-letter-rule-contactor-q) | Schematic | 1920x1080 | pass | - | 2 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.

186716 on head 0cecb2e8 (the project-rules window with Tag letters K/Q and By purpose/Always Q/Always F, then a contactor placed as -Q1), 1366x768 and 1920x1080: 2 runs, 0 failed. The commit that adds this folder changes only qa/.
