# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 0 passed, 2 failed; 2 finding(s) (2 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796217193 (unix time), source at git ad13d13230.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Review notes: resolve, reply, reopen and filter the list (192-review-notes-filter-resolve) | Schematic | 1366x768 | fail | F-001 | 1 |
| Review notes: resolve, reply, reopen and filter the list (192-review-notes-filter-resolve) | Schematic | 1920x1080 | fail | F-002 | 1 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Schematic | 1366x768 | step failed: click_text "Add as Me" | shots/192-review-notes-filter-resolve-1366x768-01-finding-1.png |
| F-002 | S3 | Schematic | 1920x1080 | step failed: click_text "Add as Me" | shots/192-review-notes-filter-resolve-1920x1080-01-finding-2.png |

### F-001 S3 step failed: click_text "Add as Me"

Scenario `192-review-notes-filter-resolve` at 1366x768. Kind: step.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text add review note`
6. `wait 6`
7. `key Enter`
8. `wait 10`
9. `text First note`
10. `click_text "Add as Me"`
11. `wait 6`
12. `key ctrl+k`
13. `wait 4`
14. `text add review note`
15. `wait 6`
16. `key Enter`
17. `wait 10`
18. `text Second note`
19. `click_text "Add as Me"`

- Expected: the step runs
- Saw: no enabled widget labelled `Add as Me` (match 1)

![F-001](shots/192-review-notes-filter-resolve-1366x768-01-finding-1.png)

### F-002 S3 step failed: click_text "Add as Me"

Scenario `192-review-notes-filter-resolve` at 1920x1080. Kind: step.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text add review note`
6. `wait 6`
7. `key Enter`
8. `wait 10`
9. `text First note`
10. `click_text "Add as Me"`
11. `wait 6`
12. `key ctrl+k`
13. `wait 4`
14. `text add review note`
15. `wait 6`
16. `key Enter`
17. `wait 10`
18. `text Second note`
19. `click_text "Add as Me"`

- Expected: the step runs
- Saw: no enabled widget labelled `Add as Me` (match 1)

![F-002](shots/192-review-notes-filter-resolve-1920x1080-01-finding-2.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
