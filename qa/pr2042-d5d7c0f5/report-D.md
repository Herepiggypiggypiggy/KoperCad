# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 12 run(s): 12 passed, 0 failed; 4 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796077265 (unix time), source at git d5d7c0f555.

> **WARNING: the program is older than the newest source file by 678 s, it was built before the latest change** The pictures may not show the current code.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Assign parts to all devices with a long device list scrolls and keeps its buttons (1582-assign-all-long-list) | Parts | 1366x768 | pass | F-001 | 3 |
| Assign parts to all devices with a long device list scrolls and keeps its buttons (1582-assign-all-long-list) | Parts | 1920x1080 | pass | F-002 | 3 |
| Assign parts to all devices says plainly when no catalog part fits (1583-assign-all-nothing-fits) | Parts | 1366x768 | pass | - | 2 |
| Assign parts to all devices says plainly when no catalog part fits (1583-assign-all-nothing-fits) | Parts | 1920x1080 | pass | - | 2 |
| Parts: Check model button shows the STEP health summary and notes (1955-parts-check-model) | Parts | 1366x768 | pass | F-003 | 3 |
| Parts: Check model button shows the STEP health summary and notes (1955-parts-check-model) | Parts | 1920x1080 | pass | - | 2 |
| Assign parts to all devices offers nothing of another family for a limit switch, a meter or a generator (2008-assign-sensor-meter-generator) | Parts | 1366x768 | pass | - | 1 |
| Assign parts to all devices offers nothing of another family for a limit switch, a meter or a generator (2008-assign-sensor-meter-generator) | Parts | 1920x1080 | pass | - | 1 |
| Parts table import: Dutch maker headers, price date, repeated order numbers, long list, palette ranking, folder picked as file (61-parts-table-audit) | Parts | 1366x768 | pass | F-004 | 11 |
| Parts table import: Dutch maker headers, price date, repeated order numbers, long list, palette ranking, folder picked as file (61-parts-table-audit) | Parts | 1920x1080 | pass | - | 10 |
| Part picker: a symbol thumbnail beside parts whose kind is clear (742-part-picker-thumbnails) | Parts | 1366x768 | pass | - | 1 |
| Part picker thumbnails at the large window size (743-part-picker-thumbnails-1920) | Parts | 1920x1080 | pass | - | 1 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Parts | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1582-assign-all-long-list-1366x768-03-finding-1.png |
| F-002 | S4 | Parts | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1582-assign-all-long-list-1920x1080-03-finding-2.png |
| F-003 | S4 | Parts | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1955-parts-check-model-1366x768-02-finding-3.png |
| F-004 | S4 | Parts | 1366x768 | 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/61-parts-table-audit-1366x768-11-finding-4.png |

### F-001 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1582-assign-all-long-list` at 1366x768. Kind: layout-maybe.

Steps:

1. `fresh`
2. `click_text "New project"`
3. `wait 20`
4. `key ctrl+k`
5. `text "Motor starter DOL"`
6. `wait 10`
7. `key Return`
8. `wait 20`
9. `click_text Options`
10. `wait 10`
11. `click_text Place #1`
12. `wait 20`
13. `key Escape`
14. `key ctrl+k`
15. `text "Frequency converter drive"`
16. `wait 10`
17. `key Return`
18. `wait 20`
19. `click_text Options`
20. `wait 10`
21. `click_text Place #1`
22. `wait 20`
23. `key Escape`
24. `key ctrl+k`
25. `text "Power supply 24 V"`
26. `wait 10`
27. `key Return`
28. `wait 20`
29. `click_text Options`
30. `wait 10`
31. `click_text Place #1`
32. `wait 20`
33. `key Escape`
34. `key ctrl+k`
35. `text "PLC network with switch"`
36. `wait 10`
37. `key Return`
38. `wait 20`
39. `click_text Options`
40. `wait 10`
41. `click_text Place #1`
42. `wait 20`
43. `key Escape`
44. `key ctrl+k`
45. `text "Assign parts to all"`
46. `wait 10`
47. `key Return`
48. `wait 20`
49. `expect "Assign parts to all devices"`
50. `shot long-list-top`
51. `scroll 683 450 -300`
52. `wait 5`
53. `shot long-list-scrolled`
54. `expect "Cancel"`
55. `expect "Tick sure parts"`
56. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Tick all' over 'Siemens 5SY6106-7'; 'Untick all' over 'Siemens 5SY6106-7'

![F-001](shots/1582-assign-all-long-list-1366x768-03-finding-1.png)

### F-002 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1582-assign-all-long-list` at 1920x1080. Kind: layout-maybe.

Steps:

1. `fresh`
2. `click_text "New project"`
3. `wait 20`
4. `key ctrl+k`
5. `text "Motor starter DOL"`
6. `wait 10`
7. `key Return`
8. `wait 20`
9. `click_text Options`
10. `wait 10`
11. `click_text Place #1`
12. `wait 20`
13. `key Escape`
14. `key ctrl+k`
15. `text "Frequency converter drive"`
16. `wait 10`
17. `key Return`
18. `wait 20`
19. `click_text Options`
20. `wait 10`
21. `click_text Place #1`
22. `wait 20`
23. `key Escape`
24. `key ctrl+k`
25. `text "Power supply 24 V"`
26. `wait 10`
27. `key Return`
28. `wait 20`
29. `click_text Options`
30. `wait 10`
31. `click_text Place #1`
32. `wait 20`
33. `key Escape`
34. `key ctrl+k`
35. `text "PLC network with switch"`
36. `wait 10`
37. `key Return`
38. `wait 20`
39. `click_text Options`
40. `wait 10`
41. `click_text Place #1`
42. `wait 20`
43. `key Escape`
44. `key ctrl+k`
45. `text "Assign parts to all"`
46. `wait 10`
47. `key Return`
48. `wait 20`
49. `expect "Assign parts to all devices"`
50. `shot long-list-top`
51. `scroll 683 450 -300`
52. `wait 5`
53. `shot long-list-scrolled`
54. `expect "Cancel"`
55. `expect "Tick sure parts"`
56. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Tick all' over 'Siemens 5SY6106-7'; 'Untick all' over 'Siemens 5SY6106-7'

![F-002](shots/1582-assign-all-long-list-1920x1080-03-finding-2.png)

### F-003 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1955-parts-check-model` at 1366x768. Kind: layout-maybe.

Steps:

1. `library qa/fixtures/library-health`
2. `fresh`
3. `key ctrl+k`
4. `text "parts"`
5. `wait 10`
6. `key Return`
7. `wait 20`
8. `text 3RT2016`
9. `wait 12`
10. `key Down`
11. `key Down`
12. `wait 8`
13. `scroll 800 450 -400`
14. `wait 8`
15. `expect "Check model"`
16. `shot before-click`
17. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Import table…' over 'Use for selected device'; 'Add CAD files…' over 'Use for selected device'

![F-003](shots/1955-parts-check-model-1366x768-02-finding-3.png)

### F-004 S4 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `61-parts-table-audit` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text import parts from a table`
6. `wait 10`
7. `shot palette`
8. `expect "Import parts from a table (CSV or Excel)"`
9. `expect_not "from a folder: from a table"`
10. `key Escape`
11. `wait 6`
12. `import_table qa/fixtures/parts/price-list-nl.csv`
13. `expect "Import parts from price-list-nl.csv"`
14. `expect "Prijsdatum"`
15. `expect "Price list date"`
16. `shot columns`
17. `check_layout`
18. `check_blank columns`
19. `click_text Rows Button`
20. `wait 10`
21. `click_text "Warning: Repeated order numbers" Button #1`
22. `wait 6`
23. `expect "more than one row"`
24. `click_text "Warning: Repeated order numbers" Button #1`
25. `wait 6`
26. `click_text "Warning: Check this row" Button #1`
27. `wait 6`
28. `expect "is not a date"`
29. `expect "not for pieces"`
30. `click_text "Warning: Check this row" Button #1`
31. `wait 6`
32. `shot rows-last`
33. `check_layout`
34. `click_text "First row" Button`
35. `wait 10`
36. `shot rows-first`
37. `check_layout`
38. `click_text "Add 4 parts to the catalog"`
39. `wait 20`
40. `shot added`
41. `answer_dialog qa/fixtures/parts/price-list-nl.csv`
42. `click_text File`
43. `wait 4`
44. `click_text "Import..."`
45. `wait 4`
46. `text "folder"`
47. `wait 4`
48. `click_text "Import parts folder"`
49. `wait 2`
50. `click_text "Import" Button #1`
51. `wait 20`
52. `expect "is a file, not a folder"`
53. `expect_not "os error"`
54. `shot folder-picked-file`
55. `import_table qa/fixtures/parts/odd-list.xlsx`
56. `expect "Import parts from odd-list.xlsx"`
57. `shot xlsx-columns`
58. `click_text Cancel`
59. `wait 6`
60. `import_table qa/fixtures/parts/not-text.csv`
61. `expect "does not look like a text file"`
62. `shot refused`
63. `import_table qa/fixtures/parts/price-list-long.csv`
64. `click_text Rows Button`
65. `wait 10`
66. `expect "Repeated"`
67. `shot rows-long`
68. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cable' over 'Warning: Repeated order numbers'; 'Add text' over 'Last row'; 'Devices' over 'Warning: Rows to check'; 'Warning: Repeated' over 'Add 40 parts to the catalog'

![F-004](shots/61-parts-table-audit-1366x768-11-finding-4.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
