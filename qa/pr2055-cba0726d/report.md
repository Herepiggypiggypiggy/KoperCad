# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 16 run(s): 16 passed, 0 failed; 9 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target/debug/kopercad`, built 1796097844 (unix time), source at git cba0726da5.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Calculations > Mechanical shows a busbar, a rail and a plate result (186700-calc-mechanical) | Calculations | 1366x768 | pass | F-001 | 8 |
| Calculations > Mechanical shows a busbar, a rail and a plate result (186700-calc-mechanical) | Calculations | 1920x1080 | pass | F-002, F-003 | 9 |
| Calculations > Mechanical with no supply current stated (186701-calc-mechanical-no-supply) | Calculations | 1366x768 | pass | - | 1 |
| Calculations > Mechanical with no supply current stated (186701-calc-mechanical-no-supply) | Calculations | 1920x1080 | pass | F-004 | 2 |
| Calculations > Mechanical: a rail with no load is not calculated (186702-calc-mechanical-bad-input-1366) | Calculations | 1366x768 | pass | F-005 | 3 |
| Calculations > Mechanical: a rail with no load is not calculated (186703-calc-mechanical-bad-input-1920) | Calculations | 1920x1080 | pass | F-006 | 3 |
| Calculations > Busbar impedance: bar impedance and current sharing with the model label (18740-calc-busbars) | Windows | 1366x768 | pass | - | 6 |
| Calculations > Busbar impedance: bar impedance and current sharing with the model label (18740-calc-busbars) | Windows | 1920x1080 | pass | - | 6 |
| Calculations: a circuit without its inputs says what it needs and the header counts it (2170-calc-circuits-need-inputs) | Calculations | 1366x768 | pass | - | 1 |
| Calculations: a circuit without its inputs says what it needs and the header counts it (2170-calc-circuits-need-inputs) | Calculations | 1920x1080 | pass | - | 1 |
| Help popups: short labels with a ? popup in Calculations, Standards check, Sizing, Print preview, Kitting and Bench output (7390-help-popups) | Windows | 1366x768 | pass | F-007 | 6 |
| Help popups: short labels with a ? popup in Calculations, Standards check, Sizing, Print preview, Kitting and Bench output (7390-help-popups) | Windows | 1920x1080 | pass | F-008 | 6 |
| Calculations: Busbar heat tab (default bar, a 600 A bar, a bar that runs away) (9701-busbar-heat-tab) | Calculations | 1366x768 | pass | - | 3 |
| Calculations: Busbar heat tab (default bar, a 600 A bar, a bar that runs away) (9701-busbar-heat-tab) | Calculations | 1920x1080 | pass | - | 3 |
| Docked windows: EPLAN import, rails and ducts, terminal rename, 3D align strip and calculations stay on screen (9942-docked-windows-import-rails-3d-strip) | Windows | 1366x768 | pass | - | 4 |
| Docked windows: EPLAN import, rails and ducts, terminal rename, 3D align strip and calculations stay on screen (9942-docked-windows-import-rails-3d-strip) | Windows | 1920x1080 | pass | F-009 | 5 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Calculations | 1366x768 | 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/186700-calc-mechanical-1366x768-08-finding-1.png |
| F-002 | S4 | Calculations | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/186700-calc-mechanical-1920x1080-05-finding-2.png |
| F-003 | S4 | Calculations | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/186700-calc-mechanical-1920x1080-09-finding-3.png |
| F-004 | S4 | Calculations | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/186701-calc-mechanical-no-supply-1920x1080-02-finding-4.png |
| F-005 | S4 | Calculations | 1366x768 | 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/186702-calc-mechanical-bad-input-1366-1366x768-03-finding-5.png |
| F-006 | S4 | Calculations | 1920x1080 | 6 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/186703-calc-mechanical-bad-input-1920-1920x1080-03-finding-6.png |
| F-007 | S4 | Windows | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7390-help-popups-1366x768-06-finding-7.png |
| F-008 | S4 | Windows | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7390-help-popups-1920x1080-06-finding-8.png |
| F-009 | S4 | Windows | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9942-docked-windows-import-rails-3d-strip-1920x1080-05-finding-9.png |

### F-001 S4 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `186700-calc-mechanical` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text calculations`
6. `wait 8`
7. `key Enter`
8. `wait 15`
9. `shot circuits-tab`
10. `click_text "Panel SCCR"`
11. `wait 10`
12. `shot panel-sccr-tab`
13. `click_text "Motor starters"`
14. `wait 10`
15. `shot starters-tab`
16. `click_text "Mechanical"`
17. `wait 10`
18. `shot mechanical-top`
19. `expect "Estimate, not a verification of the busbar or support rating"`
20. `expect "Not a safety function"`
21. `expect "Bending stress"`
22. `expect "Force on one support"`
23. `expect "swings at"`
24. `expect "at the supply"`
25. `expect "Check > Calculations > Panel SCCR"`
26. `check_layout`
27. `scroll 400 450 -300`
28. `wait 6`
29. `shot mechanical-rail`
30. `scroll 400 450 -400`
31. `wait 6`
32. `shot mechanical-rail-and-plate`
33. `expect "Deflection"`
34. `click_text "Mounting plate under device weight"`
35. `wait 6`
36. `scroll 400 450 -400`
37. `wait 6`
38. `shot mechanical-plate`
39. `expect "at the centre"`
40. `tree Mechanical`
41. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Draw' over 'Help'; 'Circuits' over 'Help'; 'Busbar impedance' over 'TH35 x 7.5'; 'Busbar impedance' over 'TH35 x 15'

![F-001](shots/186700-calc-mechanical-1366x768-08-finding-1.png)

### F-002 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `186700-calc-mechanical` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text calculations`
6. `wait 8`
7. `key Enter`
8. `wait 15`
9. `shot circuits-tab`
10. `click_text "Panel SCCR"`
11. `wait 10`
12. `shot panel-sccr-tab`
13. `click_text "Motor starters"`
14. `wait 10`
15. `shot starters-tab`
16. `click_text "Mechanical"`
17. `wait 10`
18. `shot mechanical-top`
19. `expect "Estimate, not a verification of the busbar or support rating"`
20. `expect "Not a safety function"`
21. `expect "Bending stress"`
22. `expect "Force on one support"`
23. `expect "swings at"`
24. `expect "at the supply"`
25. `expect "Check > Calculations > Panel SCCR"`
26. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Drawn wires (27)' over 'Help'

![F-002](shots/186700-calc-mechanical-1920x1080-05-finding-2.png)

### F-003 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `186700-calc-mechanical` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text calculations`
6. `wait 8`
7. `key Enter`
8. `wait 15`
9. `shot circuits-tab`
10. `click_text "Panel SCCR"`
11. `wait 10`
12. `shot panel-sccr-tab`
13. `click_text "Motor starters"`
14. `wait 10`
15. `shot starters-tab`
16. `click_text "Mechanical"`
17. `wait 10`
18. `shot mechanical-top`
19. `expect "Estimate, not a verification of the busbar or support rating"`
20. `expect "Not a safety function"`
21. `expect "Bending stress"`
22. `expect "Force on one support"`
23. `expect "swings at"`
24. `expect "at the supply"`
25. `expect "Check > Calculations > Panel SCCR"`
26. `check_layout`
27. `scroll 400 450 -300`
28. `wait 6`
29. `shot mechanical-rail`
30. `scroll 400 450 -400`
31. `wait 6`
32. `shot mechanical-rail-and-plate`
33. `expect "Deflection"`
34. `click_text "Mounting plate under device weight"`
35. `wait 6`
36. `scroll 400 450 -400`
37. `wait 6`
38. `shot mechanical-plate`
39. `expect "at the centre"`
40. `tree Mechanical`
41. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cabinets' over 'Help'; 'Motor starters' over 'Help'

![F-003](shots/186700-calc-mechanical-1920x1080-09-finding-3.png)

### F-004 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `186701-calc-mechanical-no-supply` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open crates/novo-tests/tests/golden/v0.1-motor-starter.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text calculations`
6. `wait 8`
7. `key Enter`
8. `wait 15`
9. `click_text "Mechanical"`
10. `wait 10`
11. `shot supply-button-disabled`
12. `expect_disabled "Use the current at the supply"`
13. `expect "Supply current not stated"`
14. `expect "Check > Calculations > Panel SCCR"`
15. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Not now' over 'Motor starters'

![F-004](shots/186701-calc-mechanical-no-supply-1920x1080-02-finding-4.png)

### F-005 S4 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `186702-calc-mechanical-bad-input-1366` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text calculations`
6. `wait 8`
7. `key Enter`
8. `wait 15`
9. `click_text "Mechanical"`
10. `wait 10`
11. `scroll 400 450 -300`
12. `wait 6`
13. `scroll 400 450 -400`
14. `wait 6`
15. `shot rail-before`
16. `double_click 329 510`
17. `wait 4`
18. `key ctrl+a`
19. `text 0`
20. `key Enter`
21. `wait 6`
22. `shot rail-no-load`
23. `expect "Not calculated"`
24. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Edit' over 'Help'; 'Reports' over 'one span, free ends'; 'Simulate' over 'one span, free ends'; 'Help' over 'one span, clamped ends'; 'Schematic' over 'two equal spans'

![F-005](shots/186702-calc-mechanical-bad-input-1366-1366x768-03-finding-5.png)

### F-006 S4 6 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `186703-calc-mechanical-bad-input-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text calculations`
6. `wait 8`
7. `key Enter`
8. `wait 15`
9. `click_text "Mechanical"`
10. `wait 10`
11. `scroll 400 450 -300`
12. `wait 6`
13. `scroll 400 450 -400`
14. `wait 6`
15. `shot rail-before`
16. `double_click 329 751`
17. `wait 4`
18. `key ctrl+a`
19. `text 0`
20. `key Enter`
21. `wait 6`
22. `shot rail-no-load`
23. `expect "Not calculated"`
24. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cables (1)' over 'DIN rail under device weight'; 'Hide' over 'Busbar short circuit'; 'Motor starters' over 'Help'; 'Busbar impedance' over 'Three-phase'; 'Busbar impedance' over 'Two conductors'

![F-006](shots/186703-calc-mechanical-bad-input-1920-1920x1080-03-finding-6.png)

### F-007 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7390-help-popups` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text calculations`
5. `key enter`
6. `wait 10`
7. `shot calculations`
8. `tree Help`
9. `key Escape`
10. `wait 5`
11. `key ctrl+k`
12. `text Standards check`
13. `key enter`
14. `wait 10`
15. `shot standards`
16. `tree Help`
17. `key Escape`
18. `wait 5`
19. `key ctrl+k`
20. `text size enclosure`
21. `key enter`
22. `wait 10`
23. `shot sizing`
24. `tree Help`
25. `key Escape`
26. `wait 5`
27. `key ctrl+k`
28. `text Kitting`
29. `key enter`
30. `wait 10`
31. `shot kitting`
32. `tree Help`
33. `key Escape`
34. `wait 5`
35. `key ctrl+k`
36. `text print preview`
37. `key enter`
38. `wait 10`
39. `shot print-preview`
40. `tree Help`
41. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '  Rules' over 'Workshop pack'; '50  Cable diagram' over 'Design checks as a last page'

![F-007](shots/7390-help-popups-1366x768-06-finding-7.png)

### F-008 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7390-help-popups` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text calculations`
5. `key enter`
6. `wait 10`
7. `shot calculations`
8. `tree Help`
9. `key Escape`
10. `wait 5`
11. `key ctrl+k`
12. `text Standards check`
13. `key enter`
14. `wait 10`
15. `shot standards`
16. `tree Help`
17. `key Escape`
18. `wait 5`
19. `key ctrl+k`
20. `text size enclosure`
21. `key enter`
22. `wait 10`
23. `shot sizing`
24. `tree Help`
25. `key Escape`
26. `wait 5`
27. `key ctrl+k`
28. `text Kitting`
29. `key enter`
30. `wait 10`
31. `shot kitting`
32. `tree Help`
33. `key Escape`
34. `wait 5`
35. `key ctrl+k`
36. `text print preview`
37. `key enter`
38. `wait 10`
39. `shot print-preview`
40. `tree Help`
41. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'plate' over 'Sheets and reports'; '50  Cable diagram' over 'Design checks as a last page'

![F-008](shots/7390-help-popups-1920x1080-06-finding-8.png)

### F-009 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-009](shots/9942-docked-windows-import-rails-3d-strip-1920x1080-05-finding-9.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
