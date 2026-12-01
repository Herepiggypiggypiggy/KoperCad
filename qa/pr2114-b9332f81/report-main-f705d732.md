# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 9 run(s): 7 passed, 2 failed; 5 finding(s) (4 blocking, S1 to S3).

Program: `/tmp/kc-main/debug/kopercad`, built 1796137655 (unix time), source at git f705d73213.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Light look: every workspace and the main dialogs (10-light-look) | Layout | 1366x768 | pass | - | 8 |
| Light look: every workspace and the main dialogs (10-light-look) | Layout | 1920x1080 | pass | - | 8 |
| Dialogs are windows: Preferences opens on screen, moves by its title bar and resizes (1101-dialogs-move-and-resize) | Windows | 1366x768 | pass | - | 3 |
| Windows at 1366x768: dragged to the screen edge, resized to the minimum, Reset panel layout recovers them, the dock stays on screen (1103-windows-edges-1366) | Windows | 1366x768 | pass | - | 8 |
| A settings form (Preferences) opens docked in the right strip, folds, and its close button cancels (1366x768) (1142-form-docks-right-and-cancels) | Windows | 1366x768 | pass | - | 3 |
| A settings form (Preferences) opens docked in the right strip, folds, and its close button cancels (1920x1080) (1143-form-docks-right-and-cancels-1920) | Windows | 1920x1080 | pass | - | 3 |
| Ask Claude plan and change set cards in the light look (13-ask-claude-light) | Assistant | 1366x768 | pass | - | 3 |
| Preferences scrolls with the mouse wheel at 1366x768 and has one ? in its header (20913-preferences-scroll-and-help) | Shell | 1366x768 | fail | F-001, F-002, F-003 | 7 |
| Preferences scrolls with the mouse wheel at 1366x768 and has one ? in its header (20913-preferences-scroll-and-help) | Shell | 1920x1080 | fail | F-004, F-005 | 6 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Shell | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20913-preferences-scroll-and-help-1366x768-04-finding-1.png |
| F-002 | S3 | Shell | 1366x768 | `Status bar` not on screen | shots/20913-preferences-scroll-and-help-1366x768-05-finding-2.png |
| F-003 | S3 | Shell | 1366x768 | `Buttons in Commissioning and Build mode` not on screen | shots/20913-preferences-scroll-and-help-1366x768-06-finding-3.png |
| F-004 | S3 | Shell | 1920x1080 | `Status bar` not on screen | shots/20913-preferences-scroll-and-help-1920x1080-04-finding-4.png |
| F-005 | S3 | Shell | 1920x1080 | `Buttons in Commissioning and Build mode` not on screen | shots/20913-preferences-scroll-and-help-1920x1080-05-finding-5.png |

### F-001 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20913-preferences-scroll-and-help` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 6`
7. `key Enter`
8. `wait 20`
9. `shot preferences-top`
10. `check_layout`
11. `expect_not "Unsaved changes"`
12. `click_text Help #2`
13. `wait 10`
14. `shot preferences-help-open`
15. `check_layout`
16. `click_text Help #2`
17. `wait 6`
18. `scroll 1200 500 -600`
19. `wait 10`
20. `shot preferences-scrolled`
21. `expect "Autosave every"`
22. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Auto'; '3D view' over 'Help'

![F-001](shots/20913-preferences-scroll-and-help-1366x768-04-finding-1.png)

### F-002 S3 `Status bar` not on screen

Scenario `20913-preferences-scroll-and-help` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 6`
7. `key Enter`
8. `wait 20`
9. `shot preferences-top`
10. `check_layout`
11. `expect_not "Unsaved changes"`
12. `click_text Help #2`
13. `wait 10`
14. `shot preferences-help-open`
15. `check_layout`
16. `click_text Help #2`
17. `wait 6`
18. `scroll 1200 500 -600`
19. `wait 10`
20. `shot preferences-scrolled`
21. `expect "Autosave every"`
22. `check_layout`
23. `scroll 1200 500 600`
24. `wait 10`
25. `expect "Status bar"`

- Expected: a control or text containing `Status bar`
- Saw: not found in the widget tree

![F-002](shots/20913-preferences-scroll-and-help-1366x768-05-finding-2.png)

### F-003 S3 `Buttons in Commissioning and Build mode` not on screen

Scenario `20913-preferences-scroll-and-help` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 6`
7. `key Enter`
8. `wait 20`
9. `shot preferences-top`
10. `check_layout`
11. `expect_not "Unsaved changes"`
12. `click_text Help #2`
13. `wait 10`
14. `shot preferences-help-open`
15. `check_layout`
16. `click_text Help #2`
17. `wait 6`
18. `scroll 1200 500 -600`
19. `wait 10`
20. `shot preferences-scrolled`
21. `expect "Autosave every"`
22. `check_layout`
23. `scroll 1200 500 600`
24. `wait 10`
25. `expect "Status bar"`
26. `expect "Buttons in Commissioning and Build mode"`

- Expected: a control or text containing `Buttons in Commissioning and Build mode`
- Saw: not found in the widget tree

![F-003](shots/20913-preferences-scroll-and-help-1366x768-06-finding-3.png)

### F-004 S3 `Status bar` not on screen

Scenario `20913-preferences-scroll-and-help` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 6`
7. `key Enter`
8. `wait 20`
9. `shot preferences-top`
10. `check_layout`
11. `expect_not "Unsaved changes"`
12. `click_text Help #2`
13. `wait 10`
14. `shot preferences-help-open`
15. `check_layout`
16. `click_text Help #2`
17. `wait 6`
18. `scroll 1200 500 -600`
19. `wait 10`
20. `shot preferences-scrolled`
21. `expect "Autosave every"`
22. `check_layout`
23. `scroll 1200 500 600`
24. `wait 10`
25. `expect "Status bar"`

- Expected: a control or text containing `Status bar`
- Saw: not found in the widget tree

![F-004](shots/20913-preferences-scroll-and-help-1920x1080-04-finding-4.png)

### F-005 S3 `Buttons in Commissioning and Build mode` not on screen

Scenario `20913-preferences-scroll-and-help` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 6`
7. `key Enter`
8. `wait 20`
9. `shot preferences-top`
10. `check_layout`
11. `expect_not "Unsaved changes"`
12. `click_text Help #2`
13. `wait 10`
14. `shot preferences-help-open`
15. `check_layout`
16. `click_text Help #2`
17. `wait 6`
18. `scroll 1200 500 -600`
19. `wait 10`
20. `shot preferences-scrolled`
21. `expect "Autosave every"`
22. `check_layout`
23. `scroll 1200 500 600`
24. `wait 10`
25. `expect "Status bar"`
26. `expect "Buttons in Commissioning and Build mode"`

- Expected: a control or text containing `Buttons in Commissioning and Build mode`
- Saw: not found in the widget tree

![F-005](shots/20913-preferences-scroll-and-help-1920x1080-05-finding-5.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
