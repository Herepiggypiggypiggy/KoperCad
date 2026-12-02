# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 10 run(s): 10 passed, 0 failed; 12 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/main-bin/kopercad`, built 1796209081 (unix time), source at git 697473b245 (clean main; the runner printed the sha of the scenario folder, a10550b35f, which is only where the .qa files and fixtures were read from).

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Macro editor refuses a duplicate name on screen; Macros window fits; Save as macro name has focus (20105-macro-guards-and-short-macros-window) | Macros | 1366x768 | pass | F-001 | 5 |
| Macro editor refuses a duplicate name on screen; Macros window fits; Save as macro name has focus (20105-macro-guards-and-short-macros-window) | Macros | 1920x1080 | pass | F-002 | 5 |
| Macros window shows an unreadable and a newer-version macro as rows, and refuses a hidden-file name with its reason (21160-macros-window-shows-broken-and-newer-macros) | Windows | 1366x768 | pass | F-003 | 3 |
| Macros window shows an unreadable and a newer-version macro as rows, and refuses a hidden-file name with its reason (21160-macros-window-shows-broken-and-newer-macros) | Windows | 1920x1080 | pass | F-004 | 3 |
| Docked windows: macros, wire numbering, enclosure size and enclosure list reach their buttons (9941-docked-windows-reach-their-buttons) | Windows | 1366x768 | pass | F-005, F-006, F-007 | 9 |
| Docked windows: macros, wire numbering, enclosure size and enclosure list reach their buttons (9941-docked-windows-reach-their-buttons) | Windows | 1920x1080 | pass | F-008 | 7 |
| Docked Macros, Place from a list and Edit macro parameters reach their buttons (9944-docked-macro-panes-reach-their-buttons) | Windows | 1366x768 | pass | F-009, F-010 | 5 |
| Docked Macros, Place from a list and Edit macro parameters reach their buttons (9944-docked-macro-panes-reach-their-buttons) | Windows | 1920x1080 | pass | F-011, F-012 | 5 |
| Import spreadsheet refuses a workbook with macros in a sentence (186729-workbook-with-macros-is-refused) | Schematic | 1366x768 | pass | - | 1 |
| Import spreadsheet refuses a workbook with macros in a sentence (186729-workbook-with-macros-is-refused) | Schematic | 1920x1080 | pass | - | 1 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Macros | 1366x768 | 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20105-macro-guards-and-short-macros-window-1366x768-02-finding-1.png |
| F-002 | S4 | Macros | 1920x1080 | 8 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20105-macro-guards-and-short-macros-window-1920x1080-02-finding-2.png |
| F-003 | S4 | Windows | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/21160-macros-window-shows-broken-and-newer-macros-1366x768-02-finding-3.png |
| F-004 | S4 | Windows | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/21160-macros-window-shows-broken-and-newer-macros-1920x1080-02-finding-4.png |
| F-005 | S4 | Windows | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9941-docked-windows-reach-their-buttons-1366x768-02-finding-5.png |
| F-006 | S4 | Windows | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9941-docked-windows-reach-their-buttons-1366x768-04-finding-6.png |
| F-007 | S4 | Windows | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9941-docked-windows-reach-their-buttons-1366x768-06-finding-7.png |
| F-008 | S4 | Windows | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9941-docked-windows-reach-their-buttons-1920x1080-02-finding-8.png |
| F-009 | S4 | Windows | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9944-docked-macro-panes-reach-their-buttons-1366x768-02-finding-9.png |
| F-010 | S4 | Windows | 1366x768 | 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9944-docked-macro-panes-reach-their-buttons-1366x768-05-finding-10.png |
| F-011 | S4 | Windows | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9944-docked-macro-panes-reach-their-buttons-1920x1080-02-finding-11.png |
| F-012 | S4 | Windows | 1920x1080 | 9 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9944-docked-macro-panes-reach-their-buttons-1920x1080-05-finding-12.png |

### F-001 S4 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20105-macro-guards-and-short-macros-window` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text macros window`
5. `wait 8`
6. `key Enter`
7. `wait 20`
8. `click_text "Maintenance socket with RCBO"`
9. `wait 12`
10. `shot macros-selected`
11. `expect_enabled "Place"`
12. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Hoist frequency controlled with brake an...' over 'Mounting view (suggestion)'; 'Hoist load limit with latching relay  (5...' over 'Rename'; 'Hoist load limit with latching relay  (5...' over 'Move to...'; 'Hoist load limit with latching relay  (5...' over 'Export...'; 'Hoist single-speed with rectifier brake ...' over 'Edit parameters...'

![F-001](shots/20105-macro-guards-and-short-macros-window-1366x768-02-finding-1.png)

### F-002 S4 8 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20105-macro-guards-and-short-macros-window` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text macros window`
5. `wait 8`
6. `key Enter`
7. `wait 20`
8. `click_text "Maintenance socket with RCBO"`
9. `wait 12`
10. `shot macros-selected`
11. `expect_enabled "Place"`
12. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Bridge travel two motors on one drive  (...' over 'Rename'; 'Bridge travel two motors on one drive  (...' over 'Move to...'; 'Bridge travel two motors on one drive  (...' over 'Export...'; 'Travel drive frequency controlled with b...' over 'Edit parameters...'; 'Travel drive frequency controlled with b...' over 'Place'

![F-002](shots/20105-macro-guards-and-short-macros-window-1920x1080-02-finding-2.png)

### F-003 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `21160-macros-window-shows-broken-and-newer-macros` at 1366x768. Kind: layout-maybe.

Steps:

1. `macro_library qa/fixtures/macros-broken`
2. `wait 10`
3. `key ctrl+k`
4. `wait 4`
5. `text macros`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `shot macros-error-rows`
10. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Motor feeder reversing  (46)' over 'Import...'; 'Motor feeder reversing  (46)' over 'Export pack...'

![F-003](shots/21160-macros-window-shows-broken-and-newer-macros-1366x768-02-finding-3.png)

### F-004 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `21160-macros-window-shows-broken-and-newer-macros` at 1920x1080. Kind: layout-maybe.

Steps:

1. `macro_library qa/fixtures/macros-broken`
2. `wait 10`
3. `key ctrl+k`
4. `wait 4`
5. `text macros`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `shot macros-error-rows`
10. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Brake rectifier with DC-side switching  ...' over 'Import...'; 'Brake rectifier with DC-side switching  ...' over 'Export pack...'

![F-004](shots/21160-macros-window-shows-broken-and-newer-macros-1920x1080-02-finding-4.png)

### F-005 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-005](shots/9941-docked-windows-reach-their-buttons-1366x768-02-finding-5.png)

### F-006 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-006](shots/9941-docked-windows-reach-their-buttons-1366x768-04-finding-6.png)

### F-007 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-007](shots/9941-docked-windows-reach-their-buttons-1366x768-06-finding-7.png)

### F-008 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-008](shots/9941-docked-windows-reach-their-buttons-1920x1080-02-finding-8.png)

### F-009 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9944-docked-macro-panes-reach-their-buttons` at 1366x768. Kind: layout-maybe.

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

![F-009](shots/9944-docked-macro-panes-reach-their-buttons-1366x768-02-finding-9.png)

### F-010 S4 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9944-docked-macro-panes-reach-their-buttons` at 1366x768. Kind: layout-maybe.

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
12. `open qa/fixtures/cabinet-lesson.novo`
13. `wait 20`
14. `key ctrl+k`
15. `wait 4`
16. `text place list`
17. `wait 8`
18. `key Enter`
19. `wait 10`
20. `text "F1 mcb 3p x2"`
21. `key Enter`
22. `text "K1 contactor"`
23. `key Enter`
24. `text "Q1 mccb"`
25. `key Enter`
26. `text "M1 motor"`
27. `key Enter`
28. `text "S1 button"`
29. `key Enter`
30. `text "H1 lamp"`
31. `key Enter`
32. `text "T1 transformer"`
33. `key Enter`
34. `text "X1 terminal x3"`
35. `key Enter`
36. `text "F2 fuse"`
37. `key Enter`
38. `text "K2 relay"`
39. `key Enter`
40. `text "Q2 switch"`
41. `key Enter`
42. `text "M2 motor"`
43. `key Enter`
44. `text "S2 button"`
45. `key Enter`
46. `text "H2 lamp"`
47. `key Enter`
48. `text "F3 mcb"`
49. `key Enter`
50. `text "K3 contactor"`
51. `key Enter`
52. `wait 12`
53. `shot place-list`
54. `check_layout`
55. `expect_enabled "Place "`
56. `open qa/fixtures/cabinet-lesson.novo`
57. `wait 20`
58. `key ctrl+k`
59. `wait 4`
60. `text edit macro parameters`
61. `wait 8`
62. `key Enter`
63. `wait 20`
64. `shot edit-parameters`
65. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Motor feeder reversing  (46)' over 'Import...'; 'Motor feeder reversing  (46)' over 'Export pack...'; 'Motor feeder reversing  (46)' over ''; 'Motor feeder reversing  (46)' over 'Help'; 'Hoist load limit with latching relay  (5...' over 'Add parameter'

![F-010](shots/9944-docked-macro-panes-reach-their-buttons-1366x768-05-finding-10.png)

### F-011 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9944-docked-macro-panes-reach-their-buttons` at 1920x1080. Kind: layout-maybe.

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

![F-011](shots/9944-docked-macro-panes-reach-their-buttons-1920x1080-02-finding-11.png)

### F-012 S4 9 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9944-docked-macro-panes-reach-their-buttons` at 1920x1080. Kind: layout-maybe.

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
12. `open qa/fixtures/cabinet-lesson.novo`
13. `wait 20`
14. `key ctrl+k`
15. `wait 4`
16. `text place list`
17. `wait 8`
18. `key Enter`
19. `wait 10`
20. `text "F1 mcb 3p x2"`
21. `key Enter`
22. `text "K1 contactor"`
23. `key Enter`
24. `text "Q1 mccb"`
25. `key Enter`
26. `text "M1 motor"`
27. `key Enter`
28. `text "S1 button"`
29. `key Enter`
30. `text "H1 lamp"`
31. `key Enter`
32. `text "T1 transformer"`
33. `key Enter`
34. `text "X1 terminal x3"`
35. `key Enter`
36. `text "F2 fuse"`
37. `key Enter`
38. `text "K2 relay"`
39. `key Enter`
40. `text "Q2 switch"`
41. `key Enter`
42. `text "M2 motor"`
43. `key Enter`
44. `text "S2 button"`
45. `key Enter`
46. `text "H2 lamp"`
47. `key Enter`
48. `text "F3 mcb"`
49. `key Enter`
50. `text "K3 contactor"`
51. `key Enter`
52. `wait 12`
53. `shot place-list`
54. `check_layout`
55. `expect_enabled "Place "`
56. `open qa/fixtures/cabinet-lesson.novo`
57. `wait 20`
58. `key ctrl+k`
59. `wait 4`
60. `text edit macro parameters`
61. `wait 8`
62. `key Enter`
63. `wait 20`
64. `shot edit-parameters`
65. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Brake rectifier with DC-side switching  ...' over 'Import...'; 'Brake rectifier with DC-side switching  ...' over 'Export pack...'; 'Hoist drive with encoder speed feedback ...' over ''; 'Hoist drive with encoder speed feedback ...' over 'Help'; 'Hoist drive with encoder speed feedback ...' over ''

![F-012](shots/9944-docked-macro-panes-reach-their-buttons-1920x1080-05-finding-12.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
