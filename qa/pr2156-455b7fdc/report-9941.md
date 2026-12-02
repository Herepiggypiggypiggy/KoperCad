# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 4 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796167957 (unix time), source at git 455b7fdc54.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Docked windows: macros, wire numbering, enclosure size and enclosure list reach their buttons (9941-docked-windows-reach-their-buttons) | Windows | 1366x768 | pass | F-001, F-002, F-003 | 9 |
| Docked windows: macros, wire numbering, enclosure size and enclosure list reach their buttons (9941-docked-windows-reach-their-buttons) | Windows | 1920x1080 | pass | F-004 | 7 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Windows | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9941-docked-windows-reach-their-buttons-1366x768-02-finding-1.png |
| F-002 | S4 | Windows | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9941-docked-windows-reach-their-buttons-1366x768-04-finding-2.png |
| F-003 | S4 | Windows | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9941-docked-windows-reach-their-buttons-1366x768-06-finding-3.png |
| F-004 | S4 | Windows | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9941-docked-windows-reach-their-buttons-1920x1080-02-finding-4.png |

### F-001 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9941-docked-windows-reach-their-buttons` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-lesson.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text macros`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `shot macros`
10. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Motor feeder reversing  (46)' over 'Import...'; 'Motor feeder reversing  (46)' over 'Export pack...'


### F-002 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9941-docked-windows-reach-their-buttons` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-lesson.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text macros`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `shot macros`
10. `check_layout`
11. `expect_enabled "Import..."`
12. `expect_enabled "Export pack..."`
13. `open qa/fixtures/cabinet-lesson.novo`
14. `wait 20`
15. `key ctrl+k`
16. `wait 4`
17. `text wire numbering`
18. `wait 6`
19. `key Enter`
20. `wait 30`
21. `shot numbering`
22. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'p2.1' over 'Number'


### F-003 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9941-docked-windows-reach-their-buttons` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-lesson.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text macros`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `shot macros`
10. `check_layout`
11. `expect_enabled "Import..."`
12. `expect_enabled "Export pack..."`
13. `open qa/fixtures/cabinet-lesson.novo`
14. `wait 20`
15. `key ctrl+k`
16. `wait 4`
17. `text wire numbering`
18. `wait 6`
19. `key Enter`
20. `wait 30`
21. `shot numbering`
22. `check_layout`
23. `click_text "Scheme and mode"`
24. `wait 10`
25. `shot numbering-settings`
26. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'p1.2' over 'Number'


### F-004 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9941-docked-windows-reach-their-buttons` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-lesson.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text macros`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `shot macros`
10. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Brake rectifier with DC-side switching  ...' over 'Import...'; 'Brake rectifier with DC-side switching  ...' over 'Export pack...'


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
