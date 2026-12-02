# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 0 passed, 2 failed; 4 finding(s) (4 blocking, S1 to S3).

Program: `/tmp/ctarget-main/debug/kopercad`, built 1796229328 (unix time), source at git 3d238baee7.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Right click on a pin offers Connect from here, which starts a wire at that pin (21611-pin-menu-connect-from-here) | Schematic | 1366x768 | fail | F-001, F-002 | 3 |
| (1920) Right click on a pin offers Connect from here, which starts a wire at that pin (21612-pin-menu-connect-from-here-1920) | Schematic | 1920x1080 | fail | F-003, F-004 | 3 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Schematic | 1366x768 | `Connect from here` not on screen | shots/21611-pin-menu-connect-from-here-1366x768-02-finding-1.png |
| F-002 | S3 | Schematic | 1366x768 | step failed: click_text "Connect from here" | shots/21611-pin-menu-connect-from-here-1366x768-03-finding-2.png |
| F-003 | S3 | Schematic | 1920x1080 | `Connect from here` not on screen | shots/21612-pin-menu-connect-from-here-1920-1920x1080-02-finding-3.png |
| F-004 | S3 | Schematic | 1920x1080 | step failed: click_text "Connect from here" | shots/21612-pin-menu-connect-from-here-1920-1920x1080-03-finding-4.png |

### F-001 S3 `Connect from here` not on screen

Scenario `21611-pin-menu-connect-from-here` at 1366x768. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key q`
4. `text contactor`
5. `key Return`
6. `click 930 480`
7. `wait 10`
8. `key Escape`
9. `wait 6`
10. `key Escape`
11. `wait 6`
12. `move 927 478`
13. `wait 6`
14. `click 927 478 right`
15. `wait 10`
16. `shot menu`
17. `expect "Connect from here"`

- Expected: a control or text containing `Connect from here`
- Saw: not found in the widget tree

![F-001](shots/21611-pin-menu-connect-from-here-1366x768-02-finding-1.png)

### F-002 S3 step failed: click_text "Connect from here"

Scenario `21611-pin-menu-connect-from-here` at 1366x768. Kind: step.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key q`
4. `text contactor`
5. `key Return`
6. `click 930 480`
7. `wait 10`
8. `key Escape`
9. `wait 6`
10. `key Escape`
11. `wait 6`
12. `move 927 478`
13. `wait 6`
14. `click 927 478 right`
15. `wait 10`
16. `shot menu`
17. `expect "Connect from here"`
18. `check_layout`
19. `click_text "Connect from here"`

- Expected: the step runs
- Saw: no enabled widget labelled `Connect from here` (match 1)

![F-002](shots/21611-pin-menu-connect-from-here-1366x768-03-finding-2.png)

### F-003 S3 `Connect from here` not on screen

Scenario `21612-pin-menu-connect-from-here-1920` at 1920x1080. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key q`
4. `text contactor`
5. `key Return`
6. `click 1441 676`
7. `wait 10`
8. `key Escape`
9. `wait 6`
10. `key Escape`
11. `wait 6`
12. `move 1447 673`
13. `wait 6`
14. `click 1447 673 right`
15. `wait 10`
16. `shot menu`
17. `expect "Connect from here"`

- Expected: a control or text containing `Connect from here`
- Saw: not found in the widget tree

![F-003](shots/21612-pin-menu-connect-from-here-1920-1920x1080-02-finding-3.png)

### F-004 S3 step failed: click_text "Connect from here"

Scenario `21612-pin-menu-connect-from-here-1920` at 1920x1080. Kind: step.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key q`
4. `text contactor`
5. `key Return`
6. `click 1441 676`
7. `wait 10`
8. `key Escape`
9. `wait 6`
10. `key Escape`
11. `wait 6`
12. `move 1447 673`
13. `wait 6`
14. `click 1447 673 right`
15. `wait 10`
16. `shot menu`
17. `expect "Connect from here"`
18. `check_layout`
19. `click_text "Connect from here"`

- Expected: the step runs
- Saw: no enabled widget labelled `Connect from here` (match 1)

![F-004](shots/21612-pin-menu-connect-from-here-1920-1920x1080-03-finding-4.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
