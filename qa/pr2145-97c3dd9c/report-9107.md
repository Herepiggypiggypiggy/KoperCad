# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 4 passed, 0 failed; 4 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target2/debug/kopercad`, built 1796152985 (unix time), source at git 97c3dd9c9e.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Safety functions: opening a function with an out-of-range DCavg changes nothing and it stays not rated (91070-safety-window-keeps-out-of-range-values) | Check | 1366x768 | pass | F-001 | 3 |
| Safety functions: opening a function with an out-of-range DCavg changes nothing and it stays not rated (91070-safety-window-keeps-out-of-range-values) | Check | 1920x1080 | pass | F-002 | 3 |
| Safety functions: with 26 functions the chips wrap and the last one can be reached (91071-safety-functions-chips-wrap) | Check | 1366x768 | pass | F-003 | 2 |
| Safety functions: with 26 functions the chips wrap and the last one can be reached (91071-safety-functions-chips-wrap) | Check | 1920x1080 | pass | F-004 | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Check | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/91070-safety-window-keeps-out-of-range-values-1366x768-02-finding-1.png |
| F-002 | S4 | Check | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/91070-safety-window-keeps-out-of-range-values-1920x1080-02-finding-2.png |
| F-003 | S4 | Check | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/91071-safety-functions-chips-wrap-1366x768-02-finding-3.png |
| F-004 | S4 | Check | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/91071-safety-functions-chips-wrap-1920x1080-02-finding-4.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `91070-safety-window-keeps-out-of-range-values` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/chk-safety-binding.kopercad`
2. `wait 25`
3. `key ctrl+k`
4. `wait 3`
5. `text Safety functions`
6. `wait 3`
7. `key Enter`
8. `wait 10`
9. `click_text "R dc120"`
10. `wait 5`
11. `shot window`
12. `expect "120"`
13. `expect_not "Unsaved changes"`
14. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '3D' over 'Close window'

![F-001](shots/91070-safety-window-keeps-out-of-range-values-1366x768-02-finding-1.png)

### F-002 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `91070-safety-window-keeps-out-of-range-values` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/chk-safety-binding.kopercad`
2. `wait 25`
3. `key ctrl+k`
4. `wait 3`
5. `text Safety functions`
6. `wait 3`
7. `key Enter`
8. `wait 10`
9. `click_text "R dc120"`
10. `wait 5`
11. `shot window`
12. `expect "120"`
13. `expect_not "Unsaved changes"`
14. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Drawn wires (0)' over 'R dc120'; 'Cables (0)' over 'S1'

![F-002](shots/91070-safety-window-keeps-out-of-range-values-1920x1080-02-finding-2.png)

### F-003 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `91071-safety-functions-chips-wrap` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/chk-safety-26-functions.kopercad`
2. `wait 25`
3. `key ctrl+k`
4. `wait 3`
5. `text Safety functions`
6. `wait 3`
7. `key Enter`
8. `wait 10`
9. `shot chips`
10. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '3D' over 'Close window'

![F-003](shots/91071-safety-functions-chips-wrap-1366x768-02-finding-3.png)

### F-004 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `91071-safety-functions-chips-wrap` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/chk-safety-26-functions.kopercad`
2. `wait 25`
3. `key ctrl+k`
4. `wait 3`
5. `text Safety functions`
6. `wait 3`
7. `key Enter`
8. `wait 10`
9. `shot chips`
10. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Drawn wires (0)' over 'C1 dc60'; 'Drawn wires (0)' over 'B 100y'; 'Cables (0)' over 'C3 100y dc99 PLe'

![F-004](shots/91071-safety-functions-chips-wrap-1920x1080-02-finding-4.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
