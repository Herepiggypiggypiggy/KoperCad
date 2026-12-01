# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 1 passed, 1 failed; 2 finding(s) (2 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796154410 (unix time), source at git 0fb03f9268.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Heat: the shell material chosen in Vents and fans is still there after save and reopen (2054-heat-shell-settings-survive-reopen) | Heat | 1366x768 | fail | F-001, F-002 | 4 |
| Heat: the shell material chosen in Vents and fans is still there after save and reopen (2054-heat-shell-settings-survive-reopen) | Heat | 1920x1080 | pass | - | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Heat | 1366x768 | `Aluminium` not on screen | shots/2054-heat-shell-settings-survive-reopen-1366x768-03-finding-1.png |
| F-002 | S3 | Heat | 1366x768 | `typed by you` not on screen | shots/2054-heat-shell-settings-survive-reopen-1366x768-04-finding-2.png |

### F-001 S3 `Aluminium` not on screen

Scenario `2054-heat-shell-settings-survive-reopen` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `try click_text Cancel`
8. `wait 10`
9. `click_text Steel`
10. `wait 6`
11. `click_text Aluminium`
12. `wait 20`
13. `shot typed`
14. `answer_dialog ~/Documents/KoperCAD/heat-shell-persist.kopercad`
15. `key ctrl+shift+s`
16. `wait 20`
17. `expect_file ~/Documents/KoperCAD/heat-shell-persist.kopercad 4000`
18. `open ~/Documents/KoperCAD/heat-shell-persist.kopercad`
19. `wait 30`
20. `click_text 3D #1`
21. `wait 30`
22. `click_text Heat #1`
23. `wait 20`
24. `shot reopened`
25. `expect "Aluminium"`

- Expected: a control or text containing `Aluminium`
- Saw: not found in the widget tree


### F-002 S3 `typed by you` not on screen

Scenario `2054-heat-shell-settings-survive-reopen` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `try click_text Cancel`
8. `wait 10`
9. `click_text Steel`
10. `wait 6`
11. `click_text Aluminium`
12. `wait 20`
13. `shot typed`
14. `answer_dialog ~/Documents/KoperCAD/heat-shell-persist.kopercad`
15. `key ctrl+shift+s`
16. `wait 20`
17. `expect_file ~/Documents/KoperCAD/heat-shell-persist.kopercad 4000`
18. `open ~/Documents/KoperCAD/heat-shell-persist.kopercad`
19. `wait 30`
20. `click_text 3D #1`
21. `wait 30`
22. `click_text Heat #1`
23. `wait 20`
24. `shot reopened`
25. `expect "Aluminium"`
26. `expect "typed by you"`

- Expected: a control or text containing `typed by you`
- Saw: not found in the widget tree


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
