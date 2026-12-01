# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 0 passed, 2 failed; 2 finding(s) (2 blocking, S1 to S3).

Program: `/home/user/kopercad/target/debug/kopercad`, built 1796121761 (unix time), source at git 8446dafaa8.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Issue revision: the What changed field takes typing and shows it (2190-issue-revision-field-takes-typing) | Reports | 1366x768 | fail | F-001 | 2 |
| Issue revision: the What changed field takes typing and shows it (2190-issue-revision-field-takes-typing) | Reports | 1920x1080 | fail | F-002 | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Reports | 1366x768 | `Test change for the change report` not on screen | shots/2190-issue-revision-field-takes-typing-1366x768-01-finding-1.png |
| F-002 | S3 | Reports | 1920x1080 | `Test change for the change report` not on screen | shots/2190-issue-revision-field-takes-typing-1920x1080-01-finding-2.png |

### F-001 S3 `Test change for the change report` not on screen

Scenario `2190-issue-revision-field-takes-typing` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/door-cutouts.novo`
2. `wait 20`
3. `click_text "Cabinet" #1`
4. `wait 15`
5. `key ctrl+k`
6. `wait 4`
7. `text Issue revision`
8. `wait 4`
9. `key Enter`
10. `wait 10`
11. `expect "Issue revision A"`
12. `text Test change for the change report`
13. `wait 3`
14. `expect "Test change for the change report"`

- Expected: a control or text containing `Test change for the change report`
- Saw: not found in the widget tree

![F-001](shots/2190-issue-revision-field-takes-typing-1366x768-01-finding-1.png)

### F-002 S3 `Test change for the change report` not on screen

Scenario `2190-issue-revision-field-takes-typing` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/door-cutouts.novo`
2. `wait 20`
3. `click_text "Cabinet" #1`
4. `wait 15`
5. `key ctrl+k`
6. `wait 4`
7. `text Issue revision`
8. `wait 4`
9. `key Enter`
10. `wait 10`
11. `expect "Issue revision A"`
12. `text Test change for the change report`
13. `wait 3`
14. `expect "Test change for the change report"`

- Expected: a control or text containing `Test change for the change report`
- Saw: not found in the widget tree

![F-002](shots/2190-issue-revision-field-takes-typing-1920x1080-01-finding-2.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
