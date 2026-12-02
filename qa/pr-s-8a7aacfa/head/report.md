# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796224766 (unix time), source at git 8a7aacfa18.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Save as onto a damaged project file refuses and says why (188006-save-as-onto-a-damaged-project-is-refused) | Project | 1366x768 | pass | - | 1 |
| Save as onto a damaged project file refuses and says why (188006-save-as-onto-a-damaged-project-is-refused) | Project | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
