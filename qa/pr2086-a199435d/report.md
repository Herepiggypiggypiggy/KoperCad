# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 8 run(s): 8 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/kopercad/target/debug/kopercad`, built 1796127431 (unix time), source at git a199435d9e.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Issues list: a duplicate-tag row selects both symbols, chips are plural-correct (2086-issues-duplicate-tag-selects-both) | Schematic | 1366x768 | pass | - | 2 |
| Issues list: a duplicate-tag row selects both symbols, chips are plural-correct (2086-issues-duplicate-tag-selects-both) | Schematic | 1920x1080 | pass | - | 2 |
| Triangle on a duplicate tag: popover steps 1 of 2, one warning per unwired terminal (2086b-triangle-steps-through-stacked-problems) | Schematic | 1366x768 | pass | - | 4 |
| Issues list chips: 1 warning, not 1 warnings (2086c-chips-one-warning) | Schematic | 1366x768 | pass | - | 1 |
| Issues list chips: 1 warning, not 1 warnings (2086c-chips-one-warning) | Schematic | 1920x1080 | pass | - | 1 |
| Issues rows for calculated numbers end in (planning value) and still fit (2086d-issues-rows-say-planning-value) | Check | 1366x768 | pass | - | 1 |
| Issues rows for calculated numbers end in (planning value) and still fit (2086d-issues-rows-say-planning-value) | Check | 1920x1080 | pass | - | 1 |
| Triangle on a duplicate tag: popover steps 1 of 2, one warning per unwired terminal (2086e-triangle-steps-1920) | Schematic | 1920x1080 | pass | - | 4 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
