# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 0 passed, 4 failed; 12 finding(s) (10 blocking, S1 to S3).

Program: `/tmp/main-bin/kopercad`, built 1796209081 (unix time), source at git 697473b245 (clean main; the runner printed the sha of the scenario folder, a10550b35f, which is only where the .qa files and fixtures were read from).

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Company macro shows a read-only label, Rename, Move and Edit parameters are off, Copy to my macros is in view (21290-company-macro-is-read-only) | Windows | 1366x768 | fail | F-001, F-002, F-003, F-004 | 5 |
| Company macro shows a read-only label, Rename, Move and Edit parameters are off, Copy to my macros is in view (21290-company-macro-is-read-only) | Windows | 1920x1080 | fail | F-005, F-006, F-007, F-008 | 5 |
| Macros window says a placed macro is not in your library after its file is deleted (21291-macros-window-says-placed-macro-source-is-gone) | Windows | 1366x768 | fail | F-009, F-010 | 3 |
| Macros window says a placed macro is not in your library after its file is deleted (21291-macros-window-says-placed-macro-source-is-gone) | Windows | 1920x1080 | fail | F-011, F-012 | 3 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Windows | 1366x768 | `Company macro: read-only` not on screen | shots/21290-company-macro-is-read-only-1366x768-02-finding-1.png |
| F-002 | S3 | Windows | 1366x768 | `Rename` is enabled | shots/21290-company-macro-is-read-only-1366x768-03-finding-2.png |
| F-003 | S3 | Windows | 1366x768 | `Edit parameters...` is enabled | shots/21290-company-macro-is-read-only-1366x768-04-finding-3.png |
| F-004 | S3 | Windows | 1366x768 | `Delete` is enabled | shots/21290-company-macro-is-read-only-1366x768-05-finding-4.png |
| F-005 | S3 | Windows | 1920x1080 | `Company macro: read-only` not on screen | shots/21290-company-macro-is-read-only-1920x1080-02-finding-5.png |
| F-006 | S3 | Windows | 1920x1080 | `Rename` is enabled | shots/21290-company-macro-is-read-only-1920x1080-03-finding-6.png |
| F-007 | S3 | Windows | 1920x1080 | `Edit parameters...` is enabled | shots/21290-company-macro-is-read-only-1920x1080-04-finding-7.png |
| F-008 | S3 | Windows | 1920x1080 | `Delete` is enabled | shots/21290-company-macro-is-read-only-1920x1080-05-finding-8.png |
| F-009 | S4 | Windows | 1366x768 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/21291-macros-window-says-placed-macro-source-is-gone-1366x768-02-finding-9.png |
| F-010 | S3 | Windows | 1366x768 | `is not in your library any more` not on screen | shots/21291-macros-window-says-placed-macro-source-is-gone-1366x768-03-finding-10.png |
| F-011 | S4 | Windows | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/21291-macros-window-says-placed-macro-source-is-gone-1920x1080-02-finding-11.png |
| F-012 | S3 | Windows | 1920x1080 | `is not in your library any more` not on screen | shots/21291-macros-window-says-placed-macro-source-is-gone-1920x1080-03-finding-12.png |

### F-001 S3 `Company macro: read-only` not on screen

Scenario `21290-company-macro-is-read-only` at 1366x768. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text preferences`
6. `wait 6`
7. `key Enter`
8. `wait 20`
9. `try scroll 1200 400 -3000`
10. `try scroll 1750 400 -3000`
11. `wait 5`
12. `answer_dialog qa/fixtures/macros-company`
13. `click_text "Choose..." #1`
14. `wait 15`
15. `expect "macros-company"`
16. `click_text "Done"`
17. `wait 10`
18. `key ctrl+k`
19. `wait 4`
20. `text macros`
21. `wait 6`
22. `key Enter`
23. `wait 30`
24. `click_text "Company" Button`
25. `wait 10`
26. `click_text "Heater with thermostat"`
27. `wait 10`
28. `shot company-macro`
29. `check_layout`
30. `expect "Company macro: read-only"`

- Expected: a control or text containing `Company macro: read-only`
- Saw: not found in the widget tree

![F-001](shots/21290-company-macro-is-read-only-1366x768-02-finding-1.png)

### F-002 S3 `Rename` is enabled

Scenario `21290-company-macro-is-read-only` at 1366x768. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text preferences`
6. `wait 6`
7. `key Enter`
8. `wait 20`
9. `try scroll 1200 400 -3000`
10. `try scroll 1750 400 -3000`
11. `wait 5`
12. `answer_dialog qa/fixtures/macros-company`
13. `click_text "Choose..." #1`
14. `wait 15`
15. `expect "macros-company"`
16. `click_text "Done"`
17. `wait 10`
18. `key ctrl+k`
19. `wait 4`
20. `text macros`
21. `wait 6`
22. `key Enter`
23. `wait 30`
24. `click_text "Company" Button`
25. `wait 10`
26. `click_text "Heater with thermostat"`
27. `wait 10`
28. `shot company-macro`
29. `check_layout`
30. `expect "Company macro: read-only"`
31. `expect "Copy to my macros"`
32. `expect_enabled "Copy to my macros"`
33. `expect_disabled "Rename"`

- Expected: `Rename` is disabled
- Saw: the widget tree says enabled

![F-002](shots/21290-company-macro-is-read-only-1366x768-03-finding-2.png)

### F-003 S3 `Edit parameters...` is enabled

Scenario `21290-company-macro-is-read-only` at 1366x768. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text preferences`
6. `wait 6`
7. `key Enter`
8. `wait 20`
9. `try scroll 1200 400 -3000`
10. `try scroll 1750 400 -3000`
11. `wait 5`
12. `answer_dialog qa/fixtures/macros-company`
13. `click_text "Choose..." #1`
14. `wait 15`
15. `expect "macros-company"`
16. `click_text "Done"`
17. `wait 10`
18. `key ctrl+k`
19. `wait 4`
20. `text macros`
21. `wait 6`
22. `key Enter`
23. `wait 30`
24. `click_text "Company" Button`
25. `wait 10`
26. `click_text "Heater with thermostat"`
27. `wait 10`
28. `shot company-macro`
29. `check_layout`
30. `expect "Company macro: read-only"`
31. `expect "Copy to my macros"`
32. `expect_enabled "Copy to my macros"`
33. `expect_disabled "Rename"`
34. `expect_disabled "Edit parameters..."`

- Expected: `Edit parameters...` is disabled
- Saw: the widget tree says enabled

![F-003](shots/21290-company-macro-is-read-only-1366x768-04-finding-3.png)

### F-004 S3 `Delete` is enabled

Scenario `21290-company-macro-is-read-only` at 1366x768. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text preferences`
6. `wait 6`
7. `key Enter`
8. `wait 20`
9. `try scroll 1200 400 -3000`
10. `try scroll 1750 400 -3000`
11. `wait 5`
12. `answer_dialog qa/fixtures/macros-company`
13. `click_text "Choose..." #1`
14. `wait 15`
15. `expect "macros-company"`
16. `click_text "Done"`
17. `wait 10`
18. `key ctrl+k`
19. `wait 4`
20. `text macros`
21. `wait 6`
22. `key Enter`
23. `wait 30`
24. `click_text "Company" Button`
25. `wait 10`
26. `click_text "Heater with thermostat"`
27. `wait 10`
28. `shot company-macro`
29. `check_layout`
30. `expect "Company macro: read-only"`
31. `expect "Copy to my macros"`
32. `expect_enabled "Copy to my macros"`
33. `expect_disabled "Rename"`
34. `expect_disabled "Edit parameters..."`
35. `expect_disabled "Delete"`

- Expected: `Delete` is disabled
- Saw: the widget tree says enabled

![F-004](shots/21290-company-macro-is-read-only-1366x768-05-finding-4.png)

### F-005 S3 `Company macro: read-only` not on screen

Scenario `21290-company-macro-is-read-only` at 1920x1080. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text preferences`
6. `wait 6`
7. `key Enter`
8. `wait 20`
9. `try scroll 1200 400 -3000`
10. `try scroll 1750 400 -3000`
11. `wait 5`
12. `answer_dialog qa/fixtures/macros-company`
13. `click_text "Choose..." #1`
14. `wait 15`
15. `expect "macros-company"`
16. `click_text "Done"`
17. `wait 10`
18. `key ctrl+k`
19. `wait 4`
20. `text macros`
21. `wait 6`
22. `key Enter`
23. `wait 30`
24. `click_text "Company" Button`
25. `wait 10`
26. `click_text "Heater with thermostat"`
27. `wait 10`
28. `shot company-macro`
29. `check_layout`
30. `expect "Company macro: read-only"`

- Expected: a control or text containing `Company macro: read-only`
- Saw: not found in the widget tree

![F-005](shots/21290-company-macro-is-read-only-1920x1080-02-finding-5.png)

### F-006 S3 `Rename` is enabled

Scenario `21290-company-macro-is-read-only` at 1920x1080. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text preferences`
6. `wait 6`
7. `key Enter`
8. `wait 20`
9. `try scroll 1200 400 -3000`
10. `try scroll 1750 400 -3000`
11. `wait 5`
12. `answer_dialog qa/fixtures/macros-company`
13. `click_text "Choose..." #1`
14. `wait 15`
15. `expect "macros-company"`
16. `click_text "Done"`
17. `wait 10`
18. `key ctrl+k`
19. `wait 4`
20. `text macros`
21. `wait 6`
22. `key Enter`
23. `wait 30`
24. `click_text "Company" Button`
25. `wait 10`
26. `click_text "Heater with thermostat"`
27. `wait 10`
28. `shot company-macro`
29. `check_layout`
30. `expect "Company macro: read-only"`
31. `expect "Copy to my macros"`
32. `expect_enabled "Copy to my macros"`
33. `expect_disabled "Rename"`

- Expected: `Rename` is disabled
- Saw: the widget tree says enabled

![F-006](shots/21290-company-macro-is-read-only-1920x1080-03-finding-6.png)

### F-007 S3 `Edit parameters...` is enabled

Scenario `21290-company-macro-is-read-only` at 1920x1080. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text preferences`
6. `wait 6`
7. `key Enter`
8. `wait 20`
9. `try scroll 1200 400 -3000`
10. `try scroll 1750 400 -3000`
11. `wait 5`
12. `answer_dialog qa/fixtures/macros-company`
13. `click_text "Choose..." #1`
14. `wait 15`
15. `expect "macros-company"`
16. `click_text "Done"`
17. `wait 10`
18. `key ctrl+k`
19. `wait 4`
20. `text macros`
21. `wait 6`
22. `key Enter`
23. `wait 30`
24. `click_text "Company" Button`
25. `wait 10`
26. `click_text "Heater with thermostat"`
27. `wait 10`
28. `shot company-macro`
29. `check_layout`
30. `expect "Company macro: read-only"`
31. `expect "Copy to my macros"`
32. `expect_enabled "Copy to my macros"`
33. `expect_disabled "Rename"`
34. `expect_disabled "Edit parameters..."`

- Expected: `Edit parameters...` is disabled
- Saw: the widget tree says enabled

![F-007](shots/21290-company-macro-is-read-only-1920x1080-04-finding-7.png)

### F-008 S3 `Delete` is enabled

Scenario `21290-company-macro-is-read-only` at 1920x1080. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text preferences`
6. `wait 6`
7. `key Enter`
8. `wait 20`
9. `try scroll 1200 400 -3000`
10. `try scroll 1750 400 -3000`
11. `wait 5`
12. `answer_dialog qa/fixtures/macros-company`
13. `click_text "Choose..." #1`
14. `wait 15`
15. `expect "macros-company"`
16. `click_text "Done"`
17. `wait 10`
18. `key ctrl+k`
19. `wait 4`
20. `text macros`
21. `wait 6`
22. `key Enter`
23. `wait 30`
24. `click_text "Company" Button`
25. `wait 10`
26. `click_text "Heater with thermostat"`
27. `wait 10`
28. `shot company-macro`
29. `check_layout`
30. `expect "Company macro: read-only"`
31. `expect "Copy to my macros"`
32. `expect_enabled "Copy to my macros"`
33. `expect_disabled "Rename"`
34. `expect_disabled "Edit parameters..."`
35. `expect_disabled "Delete"`

- Expected: `Delete` is disabled
- Saw: the widget tree says enabled

![F-008](shots/21290-company-macro-is-read-only-1920x1080-05-finding-8.png)

### F-009 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `21291-macros-window-says-placed-macro-source-is-gone` at 1366x768. Kind: layout-maybe.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key ctrl+k`
4. `text "place macro"`
5. `wait 5`
6. `key Enter`
7. `wait 10`
8. `click_text "Maintenance socket with RCBO" Label`
9. `wait 10`
10. `click_text Place Button`
11. `wait 20`
12. `expect "Placed Maintenance socket with RCBO"`
13. `key ctrl+k`
14. `wait 4`
15. `text macros`
16. `wait 6`
17. `key Enter`
18. `wait 30`
19. `click_text "Maintenance socket with RCBO  (9)"`
20. `wait 6`
21. `click_text "Delete" Button`
22. `wait 10`
23. `shot source-gone`
24. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Pump feeder frequency controlled  (24)' over 'Import...'; 'Pump feeder frequency controlled  (24)' over 'Export pack...'; 'Pump feeder frequency controlled  (24)' over 'Trash (1)'

![F-009](shots/21291-macros-window-says-placed-macro-source-is-gone-1366x768-02-finding-9.png)

### F-010 S3 `is not in your library any more` not on screen

Scenario `21291-macros-window-says-placed-macro-source-is-gone` at 1366x768. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key ctrl+k`
4. `text "place macro"`
5. `wait 5`
6. `key Enter`
7. `wait 10`
8. `click_text "Maintenance socket with RCBO" Label`
9. `wait 10`
10. `click_text Place Button`
11. `wait 20`
12. `expect "Placed Maintenance socket with RCBO"`
13. `key ctrl+k`
14. `wait 4`
15. `text macros`
16. `wait 6`
17. `key Enter`
18. `wait 30`
19. `click_text "Maintenance socket with RCBO  (9)"`
20. `wait 6`
21. `click_text "Delete" Button`
22. `wait 10`
23. `shot source-gone`
24. `check_layout`
25. `expect "is not in your library any more"`

- Expected: a control or text containing `is not in your library any more`
- Saw: not found in the widget tree

![F-010](shots/21291-macros-window-says-placed-macro-source-is-gone-1366x768-03-finding-10.png)

### F-011 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `21291-macros-window-says-placed-macro-source-is-gone` at 1920x1080. Kind: layout-maybe.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key ctrl+k`
4. `text "place macro"`
5. `wait 5`
6. `key Enter`
7. `wait 10`
8. `click_text "Maintenance socket with RCBO" Label`
9. `wait 10`
10. `click_text Place Button`
11. `wait 20`
12. `expect "Placed Maintenance socket with RCBO"`
13. `key ctrl+k`
14. `wait 4`
15. `text macros`
16. `wait 6`
17. `key Enter`
18. `wait 30`
19. `click_text "Maintenance socket with RCBO  (9)"`
20. `wait 6`
21. `click_text "Delete" Button`
22. `wait 10`
23. `shot source-gone`
24. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Hoist drive with encoder speed feedback ...' over 'Import...'; 'Hoist drive with encoder speed feedback ...' over 'Export pack...'; 'Hoist drive with encoder speed feedback ...' over 'Trash (1)'

![F-011](shots/21291-macros-window-says-placed-macro-source-is-gone-1920x1080-02-finding-11.png)

### F-012 S3 `is not in your library any more` not on screen

Scenario `21291-macros-window-says-placed-macro-source-is-gone` at 1920x1080. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key ctrl+k`
4. `text "place macro"`
5. `wait 5`
6. `key Enter`
7. `wait 10`
8. `click_text "Maintenance socket with RCBO" Label`
9. `wait 10`
10. `click_text Place Button`
11. `wait 20`
12. `expect "Placed Maintenance socket with RCBO"`
13. `key ctrl+k`
14. `wait 4`
15. `text macros`
16. `wait 6`
17. `key Enter`
18. `wait 30`
19. `click_text "Maintenance socket with RCBO  (9)"`
20. `wait 6`
21. `click_text "Delete" Button`
22. `wait 10`
23. `shot source-gone`
24. `check_layout`
25. `expect "is not in your library any more"`

- Expected: a control or text containing `is not in your library any more`
- Saw: not found in the widget tree

![F-012](shots/21291-macros-window-says-placed-macro-source-is-gone-1920x1080-03-finding-12.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
