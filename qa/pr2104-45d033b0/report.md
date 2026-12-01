# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 3 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target2/debug/kopercad`, built 1796137906 (unix time), source at git 45d033b08f.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Calculations: load a licensed table, go back to built-in, a refused file names the line (91041-calculations-load-tables) | Check | 1366x768 | pass | - | 3 |
| Calculations: load a licensed table, go back to built-in, a refused file names the line (91041-calculations-load-tables) | Check | 1920x1080 | pass | F-001, F-002, F-003 | 6 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Check | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/91041-calculations-load-tables-1920x1080-02-finding-1.png |
| F-002 | S4 | Check | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/91041-calculations-load-tables-1920x1080-04-finding-2.png |
| F-003 | S4 | Check | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/91041-calculations-load-tables-1920x1080-06-finding-3.png |

### F-001 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-001](shots/91041-calculations-load-tables-1920x1080-02-finding-1.png)

### F-002 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-002](shots/91041-calculations-load-tables-1920x1080-04-finding-2.png)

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
26. `click_text "Error: "`
27. `wait 4`
28. `shot refusal-popover`
29. `expect "The file was not loaded"`
30. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Drawn wires (27)' over 'Show on the drawing'

![F-003](shots/91041-calculations-load-tables-1920x1080-06-finding-3.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
