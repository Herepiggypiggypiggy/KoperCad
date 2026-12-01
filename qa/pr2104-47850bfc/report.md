# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 6 run(s): 6 passed, 0 failed; 4 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/kopercad/target/debug/kopercad`, built 1796132211 (unix time), source at git 47850bfcdc.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Calculations: has its ? and a Load licensed tables button (91040-calculations-help-and-tables-button) | Check | 1366x768 | pass | - | 1 |
| Calculations: has its ? and a Load licensed tables button (91040-calculations-help-and-tables-button) | Check | 1920x1080 | pass | F-001 | 2 |
| Calculations: load a licensed table, go back to built-in, a refused file names the line (91041-calculations-load-tables) | Check | 1366x768 | pass | - | 2 |
| Calculations: load a licensed table, go back to built-in, a refused file names the line (91041-calculations-load-tables) | Check | 1920x1080 | pass | F-002, F-003 | 4 |
| A file with duplicate terminal names opens under the refuse rule and Problems lists them (91042-duplicate-terminals-open-under-refuse) | Check | 1366x768 | pass | F-004 | 3 |
| A file with duplicate terminal names opens under the refuse rule and Problems lists them (91042-duplicate-terminals-open-under-refuse) | Check | 1920x1080 | pass | - | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Check | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/91040-calculations-help-and-tables-button-1920x1080-02-finding-1.png |
| F-002 | S4 | Check | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/91041-calculations-load-tables-1920x1080-02-finding-2.png |
| F-003 | S4 | Check | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/91041-calculations-load-tables-1920x1080-04-finding-3.png |
| F-004 | S4 | Check | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/91042-duplicate-terminals-open-under-refuse-1366x768-03-finding-4.png |

### F-001 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `91040-calculations-help-and-tables-button` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/chk-calc-rows.novo`
2. `wait 25`
3. `key ctrl+k`
4. `wait 3`
5. `text Calculations`
6. `wait 3`
7. `key Enter`
8. `wait 15`
9. `shot calculations`
10. `expect "Load licensed tables..."`
11. `expect_not "a Project settings entry is planned"`
12. `tree help`
13. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'File them' over 'Circuits'; 'Not now' over 'Motor starters'

![F-001](shots/91040-calculations-help-and-tables-button-1920x1080-02-finding-1.png)

### F-002 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `91041-calculations-load-tables` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/chk-calc-rows.novo`
2. `wait 25`
3. `key ctrl+k`
4. `wait 3`
5. `text Calculations`
6. `wait 3`
7. `key Enter`
8. `wait 15`
9. `answer_dialog qa/fixtures/tables/good.csv`
10. `click_text "Load licensed tables..."`
11. `wait 15`
12. `shot loaded`
13. `expect "licensed copy good.csv"`
14. `expect "Built-in tables"`
15. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'File them' over 'Circuits'; 'Not now' over 'Motor starters'

![F-002](shots/91041-calculations-load-tables-1920x1080-02-finding-2.png)

### F-003 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `91041-calculations-load-tables` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/chk-calc-rows.novo`
2. `wait 25`
3. `key ctrl+k`
4. `wait 3`
5. `text Calculations`
6. `wait 3`
7. `key Enter`
8. `wait 15`
9. `answer_dialog qa/fixtures/tables/good.csv`
10. `click_text "Load licensed tables..."`
11. `wait 15`
12. `shot loaded`
13. `expect "licensed copy good.csv"`
14. `expect "Built-in tables"`
15. `check_layout`
16. `click_text "Built-in tables"`
17. `wait 10`
18. `expect_not "licensed copy good.csv"`
19. `answer_dialog qa/fixtures/tables/bad.csv`
20. `click_text "Load licensed tables..."`
21. `wait 15`
22. `shot refused`
23. `expect "bad.csv"`
24. `expect "line 2:"`
25. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Drawn wires (27)' over 'Show on the drawing'

![F-003](shots/91041-calculations-load-tables-1920x1080-04-finding-3.png)

### F-004 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `91042-duplicate-terminals-open-under-refuse` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/chk-dup-terminal-refuse.novo`
2. `wait 30`
3. `shot opened`
4. `key ctrl+k`
5. `wait 3`
6. `text Problems`
7. `wait 3`
8. `key Enter`
9. `wait 12`
10. `expect "the project refuses duplicate terminal names"`
11. `shot problems`
12. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Help' over '  -K1 has no part'

![F-004](shots/91042-duplicate-terminals-open-under-refuse-1366x768-03-finding-4.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
