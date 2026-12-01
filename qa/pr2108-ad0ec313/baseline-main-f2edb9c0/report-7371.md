# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 0 passed, 2 failed; 4 finding(s) (4 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796132174 (unix time), source at git f2edb9c04f.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Project settings centre: standard, rules, languages, options and generate as tiles (7371-project-centre) | Layout | 1366x768 | fail | F-001, F-002 | 6 |
| Project settings centre: standard, rules, languages, options and generate as tiles (7371-project-centre) | Layout | 1920x1080 | fail | F-003, F-004 | 6 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Layout | 1366x768 | `Choose a setting` not on screen | shots/7371-project-centre-1366x768-03-finding-1.png |
| F-002 | S3 | Layout | 1366x768 | `Rules` not on screen | shots/7371-project-centre-1366x768-06-finding-2.png |
| F-003 | S3 | Layout | 1920x1080 | `Choose a setting` not on screen | shots/7371-project-centre-1920x1080-03-finding-3.png |
| F-004 | S3 | Layout | 1920x1080 | `Rules` not on screen | shots/7371-project-centre-1920x1080-06-finding-4.png |

### F-001 S3 `Choose a setting` not on screen

Scenario `7371-project-centre` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text File #1`
4. `wait 6`
5. `shot file-menu-one-project-row`
6. `expect "Project settings..."`
7. `click_text "Project settings..."`
8. `wait 10`
9. `shot centre-open`
10. `expect "Drawing and reports"`
11. `expect "Options and variants"`
12. `expect "Choose a setting"`

- Expected: a control or text containing `Choose a setting`
- Saw: not found in the widget tree

![F-001](shots/7371-project-centre-1366x768-03-finding-1.png)

### F-002 S3 `Rules` not on screen

Scenario `7371-project-centre` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text File #1`
4. `wait 6`
5. `shot file-menu-one-project-row`
6. `expect "Project settings..."`
7. `click_text "Project settings..."`
8. `wait 10`
9. `shot centre-open`
10. `expect "Drawing and reports"`
11. `expect "Options and variants"`
12. `expect "Choose a setting"`
13. `check_layout`
14. `click_text "Rules"`
15. `wait 6`
16. `shot centre-picked-rules`
17. `expect "The rules for wire numbers"`
18. `check_layout`
19. `click_text "Open"`
20. `wait 10`
21. `shot rules-window`
22. `expect "Rules"`

- Expected: a control or text containing `Rules`
- Saw: not found in the widget tree

![F-002](shots/7371-project-centre-1366x768-06-finding-2.png)

### F-003 S3 `Choose a setting` not on screen

Scenario `7371-project-centre` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text File #1`
4. `wait 6`
5. `shot file-menu-one-project-row`
6. `expect "Project settings..."`
7. `click_text "Project settings..."`
8. `wait 10`
9. `shot centre-open`
10. `expect "Drawing and reports"`
11. `expect "Options and variants"`
12. `expect "Choose a setting"`

- Expected: a control or text containing `Choose a setting`
- Saw: not found in the widget tree

![F-003](shots/7371-project-centre-1920x1080-03-finding-3.png)

### F-004 S3 `Rules` not on screen

Scenario `7371-project-centre` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text File #1`
4. `wait 6`
5. `shot file-menu-one-project-row`
6. `expect "Project settings..."`
7. `click_text "Project settings..."`
8. `wait 10`
9. `shot centre-open`
10. `expect "Drawing and reports"`
11. `expect "Options and variants"`
12. `expect "Choose a setting"`
13. `check_layout`
14. `click_text "Rules"`
15. `wait 6`
16. `shot centre-picked-rules`
17. `expect "The rules for wire numbers"`
18. `check_layout`
19. `click_text "Open"`
20. `wait 10`
21. `shot rules-window`
22. `expect "Rules"`

- Expected: a control or text containing `Rules`
- Saw: not found in the widget tree

![F-004](shots/7371-project-centre-1920x1080-06-finding-4.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
