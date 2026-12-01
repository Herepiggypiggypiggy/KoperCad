# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 18 run(s): 18 passed, 0 failed; 7 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796098027 (unix time), source at git 8a846680de.

> **WARNING: the program is older than the HEAD commit by 157 s, rebuild before testing** The pictures may not show the current code.

App: 1280.0x688.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| 3D Heat vents: the Cooling selection proposes a fan and the Vents panel adds it (110-3d-heat-vents-cooling) | 3D | 1280x688 | pass | F-001, F-002, F-003 | 6 |
| 3D Heat vents: the Cooling selection proposes a fan and the Vents panel adds it (110-3d-heat-vents-cooling) | 3D | 1366x768 | pass | F-004, F-005 | 5 |
| 3D Heat vents: the Cooling selection proposes a fan and the Vents panel adds it (110-3d-heat-vents-cooling) | 3D | 1920x1080 | pass | - | 3 |
| 3D Heat: the status line sits on its own row, and the Cooling advice window shows its notes once (112-3d-heat-panel-row-and-advice) | 3D | 1280x688 | pass | F-006 | 4 |
| 3D Heat: the status line sits on its own row, and the Cooling advice window shows its notes once (112-3d-heat-panel-row-and-advice) | 3D | 1366x768 | pass | - | 3 |
| 3D Heat: the status line sits on its own row, and the Cooling advice window shows its notes once (112-3d-heat-panel-row-and-advice) | 3D | 1920x1080 | pass | - | 3 |
| 3D Heat: Shell setup in Vents and fans, model words visible without hovering (19690-3d-heat-shell-setup) | 3D | 1366x768 | pass | - | 2 |
| 3D Heat: Shell setup in Vents and fans, model words visible without hovering (19690-3d-heat-shell-setup) | 3D | 1920x1080 | pass | - | 2 |
| Size the enclosure: Use enclosure stores the inside size, and Power loss missing rows (2006a-size-use-enclosure-loss) | Cabinet | 1366x768 | pass | F-007 | 5 |
| (wide) Size the enclosure: Use enclosure stores the inside size, and Power loss missing rows (2006b-size-use-enclosure-loss-wide) | Cabinet | 1920x1080 | pass | - | 4 |
| Enclosures window: stainless and outdoor types with wall and IP, nothing clipped (2009a-enclosures-window-types) | Cabinet | 1366x768 | pass | - | 3 |
| Enclosures window: stainless and outdoor types with wall and IP, nothing clipped (2009a-enclosures-window-types) | Cabinet | 1920x1080 | pass | - | 3 |
| Size the enclosure: an inside limit below the ambient says no cooling can reach it (2043-size-inside-below-ambient-and-fan-card) | Cabinet | 1366x768 | pass | - | 1 |
| (wide) Size the enclosure: an inside limit below the ambient says no cooling can reach it (2044-size-inside-below-ambient-and-fan-card-wide) | Cabinet | 1920x1080 | pass | - | 1 |
| Vents and fans: the fan card has no explanatory sentence and insulation reads 20 mm once (2045-vents-fan-card-and-insulation) | 3D | 1366x768 | pass | - | 2 |
| (wide) Vents and fans: the fan card has no explanatory sentence and insulation reads 20 mm once (2046-vents-fan-card-and-insulation-wide) | 3D | 1920x1080 | pass | - | 2 |
| Help icons: the 3D Heat strip, Heat panel and Vents window carry no explanation text (7430-help-icons-3d-heat) | 3D | 1366x768 | pass | - | 4 |
| Help icons: the 3D Heat strip, Heat panel and Vents window carry no explanation text (7430-help-icons-3d-heat) | 3D | 1920x1080 | pass | - | 4 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | 3D | 1280x688 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/110-3d-heat-vents-cooling-1280x688-02-finding-1.png |
| F-002 | S4 | 3D | 1280x688 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/110-3d-heat-vents-cooling-1280x688-04-finding-2.png |
| F-003 | S4 | 3D | 1280x688 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/110-3d-heat-vents-cooling-1280x688-06-finding-3.png |
| F-004 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/110-3d-heat-vents-cooling-1366x768-03-finding-4.png |
| F-005 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/110-3d-heat-vents-cooling-1366x768-05-finding-5.png |
| F-006 | S4 | 3D | 1280x688 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/112-3d-heat-panel-row-and-advice-1280x688-02-finding-6.png |
| F-007 | S4 | Cabinet | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/2006a-size-use-enclosure-loss-1366x768-05-finding-7.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `110-3d-heat-vents-cooling` at 1280x688. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait 10`
9. `click_text Auto #1`
10. `wait 10`
11. `wait 30`
12. `try click_text Cancel`
13. `wait 30`
14. `try click_text Cancel`
15. `wait 20`
16. `click_text "Settings for the next run"`
17. `wait 10`
18. `click_text Quick`
19. `wait 10`
20. `click_text Simulate #2`
21. `wait_s 200`
22. `expect_not "Preliminary"`
23. `move 700 650`
24. `wait 10`
25. `click_text "Cooling selection"`
26. `wait 10`
27. `shot proposal`
28. `expect "Cooling selection proposes"`
29. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Off' over ''

![F-001](shots/110-3d-heat-vents-cooling-1280x688-02-finding-1.png)

### F-002 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `110-3d-heat-vents-cooling` at 1280x688. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait 10`
9. `click_text Auto #1`
10. `wait 10`
11. `wait 30`
12. `try click_text Cancel`
13. `wait 30`
14. `try click_text Cancel`
15. `wait 20`
16. `click_text "Settings for the next run"`
17. `wait 10`
18. `click_text Quick`
19. `wait 10`
20. `click_text Simulate #2`
21. `wait_s 200`
22. `expect_not "Preliminary"`
23. `move 700 650`
24. `wait 10`
25. `click_text "Cooling selection"`
26. `wait 10`
27. `shot proposal`
28. `expect "Cooling selection proposes"`
29. `check_layout`
30. `click_text "Add the filter fan and a grille to the cabinet"`
31. `wait 20`
32. `shot added`
33. `expect "Already added"`
34. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '3D hints' over 'Undo'; 'Streamlines' over ''

![F-002](shots/110-3d-heat-vents-cooling-1280x688-04-finding-2.png)

### F-003 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `110-3d-heat-vents-cooling` at 1280x688. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait 10`
9. `click_text Auto #1`
10. `wait 10`
11. `wait 30`
12. `try click_text Cancel`
13. `wait 30`
14. `try click_text Cancel`
15. `wait 20`
16. `click_text "Settings for the next run"`
17. `wait 10`
18. `click_text Quick`
19. `wait 10`
20. `click_text Simulate #2`
21. `wait_s 200`
22. `expect_not "Preliminary"`
23. `move 700 650`
24. `wait 10`
25. `click_text "Cooling selection"`
26. `wait 10`
27. `shot proposal`
28. `expect "Cooling selection proposes"`
29. `check_layout`
30. `click_text "Add the filter fan and a grille to the cabinet"`
31. `wait 20`
32. `shot added`
33. `expect "Already added"`
34. `check_layout`
35. `key ctrl+k`
36. `wait 6`
37. `text preferences`
38. `wait 8`
39. `key Enter`
40. `wait 10`
41. `click_text Light`
42. `wait 10`
43. `key Escape`
44. `wait 20`
45. `shot added-light`
46. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '3D hints' over 'Undo'; 'Streamlines' over ''

![F-003](shots/110-3d-heat-vents-cooling-1280x688-06-finding-3.png)

### F-004 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `110-3d-heat-vents-cooling` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait 10`
9. `click_text Auto #1`
10. `wait 10`
11. `wait 30`
12. `try click_text Cancel`
13. `wait 30`
14. `try click_text Cancel`
15. `wait 20`
16. `click_text "Settings for the next run"`
17. `wait 10`
18. `click_text Quick`
19. `wait 10`
20. `click_text Simulate #2`
21. `wait_s 200`
22. `expect_not "Preliminary"`
23. `move 700 650`
24. `wait 10`
25. `click_text "Cooling selection"`
26. `wait 10`
27. `shot proposal`
28. `expect "Cooling selection proposes"`
29. `check_layout`
30. `click_text "Add the filter fan and a grille to the cabinet"`
31. `wait 20`
32. `shot added`
33. `expect "Already added"`
34. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-004](shots/110-3d-heat-vents-cooling-1366x768-03-finding-4.png)

### F-005 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `110-3d-heat-vents-cooling` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait 10`
9. `click_text Auto #1`
10. `wait 10`
11. `wait 30`
12. `try click_text Cancel`
13. `wait 30`
14. `try click_text Cancel`
15. `wait 20`
16. `click_text "Settings for the next run"`
17. `wait 10`
18. `click_text Quick`
19. `wait 10`
20. `click_text Simulate #2`
21. `wait_s 200`
22. `expect_not "Preliminary"`
23. `move 700 650`
24. `wait 10`
25. `click_text "Cooling selection"`
26. `wait 10`
27. `shot proposal`
28. `expect "Cooling selection proposes"`
29. `check_layout`
30. `click_text "Add the filter fan and a grille to the cabinet"`
31. `wait 20`
32. `shot added`
33. `expect "Already added"`
34. `check_layout`
35. `key ctrl+k`
36. `wait 6`
37. `text preferences`
38. `wait 8`
39. `key Enter`
40. `wait 10`
41. `click_text Light`
42. `wait 10`
43. `key Escape`
44. `wait 20`
45. `shot added-light`
46. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-005](shots/110-3d-heat-vents-cooling-1366x768-05-finding-5.png)

### F-006 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `112-3d-heat-panel-row-and-advice` at 1280x688. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait 10`
9. `click_text Auto #1`
10. `wait 10`
11. `wait 30`
12. `try click_text Cancel`
13. `wait 30`
14. `try click_text Cancel`
15. `wait 20`
16. `click_text "Settings for the next run"`
17. `wait 10`
18. `click_text Quick`
19. `wait 10`
20. `click_text Simulate #2`
21. `wait_s 45`
22. `shot heat-panel-after-run`
23. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Off' over ''

![F-006](shots/112-3d-heat-panel-row-and-advice-1280x688-02-finding-6.png)

### F-007 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `2006a-size-use-enclosure-loss` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-no-loss-data.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Size enclosure"`
6. `wait 20`
7. `scroll 1200 200 -300`
8. `wait 10`
9. `shot loss-rows`
10. `scroll 1200 200 -600`
11. `wait 10`
12. `click_text "Enclosures..."`
13. `wait 10`
14. `answer_dialog qa/fixtures/enclosures-pr2006.csv`
15. `click_text "Import CSV..."`
16. `wait 20`
17. `key Escape`
18. `wait 10`
19. `shot size-use-enclosure`
20. `scroll 1200 200 600`
21. `wait 10`
22. `shot size-use-enclosure-top`
23. `expect "Power loss missing"`
24. `scroll 1200 200 -150`
25. `wait 10`
26. `click_text "Use Box 1000x1500"`
27. `wait 20`
28. `shot use-enclosure-clicked`
29. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '▶ Heat not run' over 'Lesson: Where it gets hot, and how big t...'

![F-007](shots/2006a-size-use-enclosure-loss-1366x768-05-finding-7.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
