# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796223397 (unix time), source at git 7459f2b256.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Commissioning: a field results file from a newer KoperCAD says so in words (188004-field-import-newer-file-says-so) | Commissioning | 1366x768 | pass | - | 1 |
| Commissioning: a field results file from a newer KoperCAD says so in words (188004-field-import-newer-file-says-so) | Commissioning | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
