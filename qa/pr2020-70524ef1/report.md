# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 4 passed, 0 failed; 10 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/kc-target/debug/kopercad`, built 1796058672 (unix time), source at git 70524ef1f9.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Docked windows: macros, wire numbering, enclosure size and enclosure list reach their buttons (9941-docked-windows-reach-their-buttons) | Windows | 1366x768 | pass | F-001, F-002, F-003 | 9 |
| Docked windows: macros, wire numbering, enclosure size and enclosure list reach their buttons (9941-docked-windows-reach-their-buttons) | Windows | 1920x1080 | pass | F-004, F-005, F-006 | 9 |
| Docked windows: EPLAN import, rails and ducts, terminal rename, 3D align strip and calculations stay on screen (9942-docked-windows-import-rails-3d-strip) | Windows | 1366x768 | pass | F-007, F-008 | 6 |
| Docked windows: EPLAN import, rails and ducts, terminal rename, 3D align strip and calculations stay on screen (9942-docked-windows-import-rails-3d-strip) | Windows | 1920x1080 | pass | F-009, F-010 | 6 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Windows | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9941-docked-windows-reach-their-buttons-1366x768-02-finding-1.png |
| F-002 | S4 | Windows | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9941-docked-windows-reach-their-buttons-1366x768-04-finding-2.png |
| F-003 | S4 | Windows | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9941-docked-windows-reach-their-buttons-1366x768-06-finding-3.png |
| F-004 | S4 | Windows | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9941-docked-windows-reach-their-buttons-1920x1080-02-finding-4.png |
| F-005 | S4 | Windows | 1920x1080 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9941-docked-windows-reach-their-buttons-1920x1080-05-finding-5.png |
| F-006 | S4 | Windows | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9941-docked-windows-reach-their-buttons-1920x1080-09-finding-6.png |
| F-007 | S4 | Windows | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9942-docked-windows-import-rails-3d-strip-1366x768-03-finding-7.png |
| F-008 | S4 | Windows | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9942-docked-windows-import-rails-3d-strip-1366x768-06-finding-8.png |
| F-009 | S4 | Windows | 1920x1080 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9942-docked-windows-import-rails-3d-strip-1920x1080-03-finding-9.png |
| F-010 | S4 | Windows | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9942-docked-windows-import-rails-3d-strip-1920x1080-06-finding-10.png |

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
- Saw: 'Brake rectifier with DC-side switching  ...' over 'Import...'; 'Brake rectifier with DC-side switching  ...' over 'Export pack...'

![F-001](shots/9941-docked-windows-reach-their-buttons-1366x768-02-finding-1.png)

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

![F-002](shots/9941-docked-windows-reach-their-buttons-1366x768-04-finding-2.png)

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

![F-003](shots/9941-docked-windows-reach-their-buttons-1366x768-06-finding-3.png)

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

![F-004](shots/9941-docked-windows-reach-their-buttons-1920x1080-02-finding-4.png)

### F-005 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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
- Saw: 'Reports' over 'Close window'; ' New' over 'Scheme and mode'; 'Help' over 'Reuse freed numbers'; 'Drawn wires (27)' over '6'; 'p2.1' over 'Number'

![F-005](shots/9941-docked-windows-reach-their-buttons-1920x1080-05-finding-5.png)

### F-006 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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
27. `expect "Renumber all"`
28. `expect "Digits"`
29. `open qa/fixtures/cabinet-lesson.novo`
30. `wait 20`
31. `click_text Cabinet #1`
32. `wait 30`
33. `key ctrl+k`
34. `wait 4`
35. `text size the enclosure`
36. `wait 6`
37. `key Enter`
38. `wait 30`
39. `shot size`
40. `check_layout`
41. `expect_enabled "Enclosures..."`
42. `click_text "Enclosures..."`
43. `wait 30`
44. `shot enclosures`
45. `check_layout`
46. `click_text "Add"`
47. `wait 20`
48. `expect "Remove"`
49. `shot enclosures-added`
50. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'File them' over 'Enclosure 1'; 'Not now' over 'Enclosure 1'

![F-006](shots/9941-docked-windows-reach-their-buttons-1920x1080-09-finding-6.png)

### F-007 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9942-docked-windows-import-rails-3d-strip` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog crates/novo-interop/tests/fixtures/pxf/synthetic-small.epj`
4. `key ctrl+k`
5. `wait 4`
6. `text Import EPLAN project`
7. `wait 6`
8. `key Enter`
9. `wait 20`
10. `shot eplan-import`
11. `check_layout`
12. `click_text Import #1 Button`
13. `wait 20`
14. `expect_scene Q1`
15. `open qa/fixtures/cabinet-lesson.novo`
16. `wait 20`
17. `click_text Cabinet #1`
18. `wait 30`
19. `key ctrl+k`
20. `wait 3`
21. `text rails and ducts`
22. `wait 4`
23. `key Enter`
24. `wait 20`
25. `shot rails`
26. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cabinet' over 'Close window'; '+CAB' over 'Lesson: Rails and wiring ducts'; '  Rules' over 'Add duct'; '  Plate setup' over 'Add vertical duct'; '  Size enclosure' over 'Centre rails on devices'

![F-007](shots/9942-docked-windows-import-rails-3d-strip-1366x768-03-finding-7.png)

### F-008 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9942-docked-windows-import-rails-3d-strip` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog crates/novo-interop/tests/fixtures/pxf/synthetic-small.epj`
4. `key ctrl+k`
5. `wait 4`
6. `text Import EPLAN project`
7. `wait 6`
8. `key Enter`
9. `wait 20`
10. `shot eplan-import`
11. `check_layout`
12. `click_text Import #1 Button`
13. `wait 20`
14. `expect_scene Q1`
15. `open qa/fixtures/cabinet-lesson.novo`
16. `wait 20`
17. `click_text Cabinet #1`
18. `wait 30`
19. `key ctrl+k`
20. `wait 3`
21. `text rails and ducts`
22. `wait 4`
23. `key Enter`
24. `wait 20`
25. `shot rails`
26. `check_layout`
27. `expect "Carries"`
28. `open qa/fixtures/cabinet-lesson.novo`
29. `wait 20`
30. `click_text 3D #1`
31. `wait 60`
32. `key ctrl+k`
33. `wait 3`
34. `text Select all devices`
35. `wait 4`
36. `key Enter`
37. `wait 20`
38. `shot align-strip`
39. `check_layout`
40. `expect_enabled "Spread down"`
41. `expect_enabled "Bottom"`
42. `open qa/fixtures/cabinet-lesson.novo`
43. `wait 20`
44. `key ctrl+k`
45. `wait 3`
46. `text calculations`
47. `wait 4`
48. `key Enter`
49. `wait 30`
50. `shot calculations`
51. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '3D' over 'Close window'

![F-008](shots/9942-docked-windows-import-rails-3d-strip-1366x768-06-finding-8.png)

### F-009 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9942-docked-windows-import-rails-3d-strip` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog crates/novo-interop/tests/fixtures/pxf/synthetic-small.epj`
4. `key ctrl+k`
5. `wait 4`
6. `text Import EPLAN project`
7. `wait 6`
8. `key Enter`
9. `wait 20`
10. `shot eplan-import`
11. `check_layout`
12. `click_text Import #1 Button`
13. `wait 20`
14. `expect_scene Q1`
15. `open qa/fixtures/cabinet-lesson.novo`
16. `wait 20`
17. `click_text Cabinet #1`
18. `wait 30`
19. `key ctrl+k`
20. `wait 3`
21. `text rails and ducts`
22. `wait 4`
23. `key Enter`
24. `wait 20`
25. `shot rails`
26. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Reports' over 'Close window'; ' New' over 'Lesson: Rails and wiring ducts'; 'File them' over 'Rail 94'; '+CAB' over 'Add duct'; '  Rules' over 'Centre rails on devices'

![F-009](shots/9942-docked-windows-import-rails-3d-strip-1920x1080-03-finding-9.png)

### F-010 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9942-docked-windows-import-rails-3d-strip` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog crates/novo-interop/tests/fixtures/pxf/synthetic-small.epj`
4. `key ctrl+k`
5. `wait 4`
6. `text Import EPLAN project`
7. `wait 6`
8. `key Enter`
9. `wait 20`
10. `shot eplan-import`
11. `check_layout`
12. `click_text Import #1 Button`
13. `wait 20`
14. `expect_scene Q1`
15. `open qa/fixtures/cabinet-lesson.novo`
16. `wait 20`
17. `click_text Cabinet #1`
18. `wait 30`
19. `key ctrl+k`
20. `wait 3`
21. `text rails and ducts`
22. `wait 4`
23. `key Enter`
24. `wait 20`
25. `shot rails`
26. `check_layout`
27. `expect "Carries"`
28. `open qa/fixtures/cabinet-lesson.novo`
29. `wait 20`
30. `click_text 3D #1`
31. `wait 60`
32. `key ctrl+k`
33. `wait 3`
34. `text Select all devices`
35. `wait 4`
36. `key Enter`
37. `wait 20`
38. `shot align-strip`
39. `check_layout`
40. `expect_enabled "Spread down"`
41. `expect_enabled "Bottom"`
42. `open qa/fixtures/cabinet-lesson.novo`
43. `wait 20`
44. `key ctrl+k`
45. `wait 3`
46. `text calculations`
47. `wait 4`
48. `key Enter`
49. `wait 30`
50. `shot calculations`
51. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Not now' over 'Motor starters'

![F-010](shots/9942-docked-windows-import-rails-3d-strip-1920x1080-06-finding-10.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
