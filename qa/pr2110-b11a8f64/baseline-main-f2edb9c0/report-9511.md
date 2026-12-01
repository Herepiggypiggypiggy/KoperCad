# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 1 run(s): 0 passed, 1 failed; 4 finding(s) (4 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796132174 (unix time), source at git f2edb9c04f.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| EMC findings are triangles on the drawing, with a popover and a fix preview (1366x768) (9511-emc-triangles-popover-1366x768) | Check | 1366x768 | fail | F-001, F-002, F-003, F-004 | 6 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Check | 1366x768 | `Open EMC check` not on screen | shots/9511-emc-triangles-popover-1366x768-1366x768-02-finding-1.png |
| F-002 | S3 | Check | 1366x768 | `Sensitive device near drive` not on screen | shots/9511-emc-triangles-popover-1366x768-1366x768-03-finding-2.png |
| F-003 | S3 | Check | 1366x768 | `Preview the fix` not on screen | shots/9511-emc-triangles-popover-1366x768-1366x768-04-finding-3.png |
| F-004 | S3 | Check | 1366x768 | step failed: click_text "Preview the fix" Button | shots/9511-emc-triangles-popover-1366x768-1366x768-06-finding-4.png |

### F-001 S3 `Open EMC check` not on screen

Scenario `9511-emc-triangles-popover-1366x768` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/emc-cabinet.novo`
2. `wait 20`
3. `key ctrl+k`
4. `text EMC check`
5. `key enter`
6. `wait 10`
7. `click_text "Run the EMC rules with the design checks"`
8. `wait 10`
9. `key Escape`
10. `wait 10`
11. `shot emc-triangles`
12. `check_layout`
13. `click 255 158`
14. `wait 6`
15. `expect "Open EMC check"`

- Expected: a control or text containing `Open EMC check`
- Saw: not found in the widget tree

![F-001](shots/9511-emc-triangles-popover-1366x768-1366x768-02-finding-1.png)

### F-002 S3 `Sensitive device near drive` not on screen

Scenario `9511-emc-triangles-popover-1366x768` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/emc-cabinet.novo`
2. `wait 20`
3. `key ctrl+k`
4. `text EMC check`
5. `key enter`
6. `wait 10`
7. `click_text "Run the EMC rules with the design checks"`
8. `wait 10`
9. `key Escape`
10. `wait 10`
11. `shot emc-triangles`
12. `check_layout`
13. `click 255 158`
14. `wait 6`
15. `expect "Open EMC check"`
16. `expect "Sensitive device near drive"`

- Expected: a control or text containing `Sensitive device near drive`
- Saw: not found in the widget tree

![F-002](shots/9511-emc-triangles-popover-1366x768-1366x768-03-finding-2.png)

### F-003 S3 `Preview the fix` not on screen

Scenario `9511-emc-triangles-popover-1366x768` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/emc-cabinet.novo`
2. `wait 20`
3. `key ctrl+k`
4. `text EMC check`
5. `key enter`
6. `wait 10`
7. `click_text "Run the EMC rules with the design checks"`
8. `wait 10`
9. `key Escape`
10. `wait 10`
11. `shot emc-triangles`
12. `check_layout`
13. `click 255 158`
14. `wait 6`
15. `expect "Open EMC check"`
16. `expect "Sensitive device near drive"`
17. `expect "Preview the fix"`

- Expected: a control or text containing `Preview the fix`
- Saw: not found in the widget tree

![F-003](shots/9511-emc-triangles-popover-1366x768-1366x768-04-finding-3.png)

### F-004 S3 step failed: click_text "Preview the fix" Button

Scenario `9511-emc-triangles-popover-1366x768` at 1366x768. Kind: step.

Steps:

1. `open qa/fixtures/emc-cabinet.novo`
2. `wait 20`
3. `key ctrl+k`
4. `text EMC check`
5. `key enter`
6. `wait 10`
7. `click_text "Run the EMC rules with the design checks"`
8. `wait 10`
9. `key Escape`
10. `wait 10`
11. `shot emc-triangles`
12. `check_layout`
13. `click 255 158`
14. `wait 6`
15. `expect "Open EMC check"`
16. `expect "Sensitive device near drive"`
17. `expect "Preview the fix"`
18. `shot emc-popover`
19. `check_layout`
20. `click_text "Preview the fix" Button`

- Expected: the step runs
- Saw: no enabled widget labelled `Preview the fix` (match 1)

![F-004](shots/9511-emc-triangles-popover-1366x768-1366x768-06-finding-4.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
