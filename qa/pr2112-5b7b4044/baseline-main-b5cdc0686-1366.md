# KoperCAD QA run

Platform linux, window sizes 1366x768. 3 run(s): 1 passed, 2 failed; 14 finding(s) (14 blocking, S1 to S3).

Program: `/tmp/s4/kopercad-main`, built 1796134556 (unix time), source at git 5b7b404431.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Parts table import: AWG and kcmil conductor sizes are converted to mm² (187002-parts-table-awg-conductor-sizes) | Parts | 1366x768 | fail | F-001, F-002, F-003, F-004, F-005, F-006, F-007 | 10 |
| Parts table import: AWG and kcmil conductor sizes are converted to mm² (187002-parts-table-awg-conductor-sizes) | Parts | 1920x1080 | fail | F-008, F-009, F-010, F-011, F-012, F-013, F-014 | 10 |
| Parts table import (mapping, preview, add) (21-parts-table-import) | Parts | 1366x768 | pass | - | 5 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Parts | 1366x768 | `AWG to mm²` not on screen | shots/187002-parts-table-awg-conductor-sizes-1366x768-02-finding-1.png |
| F-002 | S3 | Parts | 1366x768 | `Conductor mm²` not on screen | shots/187002-parts-table-awg-conductor-sizes-1366x768-04-finding-2.png |
| F-003 | S3 | Parts | 1366x768 | `0.326 ... 5.261` not on screen | shots/187002-parts-table-awg-conductor-sizes-1366x768-05-finding-3.png |
| F-004 | S3 | Parts | 1366x768 | `up to 107.219` not on screen | shots/187002-parts-table-awg-conductor-sizes-1366x768-06-finding-4.png |
| F-005 | S3 | Parts | 1366x768 | `3.309 ... 253.354` not on screen | shots/187002-parts-table-awg-conductor-sizes-1366x768-07-finding-5.png |
| F-006 | S3 | Parts | 1366x768 | `up to 2.081` not on screen | shots/187002-parts-table-awg-conductor-sizes-1366x768-08-finding-6.png |
| F-007 | S3 | Parts | 1366x768 | step failed: click_text "Warning: Check this row" Button #2 | shots/187002-parts-table-awg-conductor-sizes-1366x768-10-finding-7.png |
| F-008 | S3 | Parts | 1920x1080 | `AWG to mm²` not on screen | shots/187002-parts-table-awg-conductor-sizes-1920x1080-02-finding-8.png |
| F-009 | S3 | Parts | 1920x1080 | `Conductor mm²` not on screen | shots/187002-parts-table-awg-conductor-sizes-1920x1080-04-finding-9.png |
| F-010 | S3 | Parts | 1920x1080 | `0.326 ... 5.261` not on screen | shots/187002-parts-table-awg-conductor-sizes-1920x1080-05-finding-10.png |
| F-011 | S3 | Parts | 1920x1080 | `up to 107.219` not on screen | shots/187002-parts-table-awg-conductor-sizes-1920x1080-06-finding-11.png |
| F-012 | S3 | Parts | 1920x1080 | `3.309 ... 253.354` not on screen | shots/187002-parts-table-awg-conductor-sizes-1920x1080-07-finding-12.png |
| F-013 | S3 | Parts | 1920x1080 | `up to 2.081` not on screen | shots/187002-parts-table-awg-conductor-sizes-1920x1080-08-finding-13.png |
| F-014 | S3 | Parts | 1920x1080 | step failed: click_text "Warning: Check this row" Button #2 | shots/187002-parts-table-awg-conductor-sizes-1920x1080-10-finding-14.png |

### F-001 S3 `AWG to mm²` not on screen

Scenario `187002-parts-table-awg-conductor-sizes` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog qa/fixtures/parts/awg-terminals.csv`
4. `click_text File`
5. `wait 4`
6. `click_text "Import..."`
7. `wait 4`
8. `text "table"`
9. `wait 4`
10. `click_text "Import parts table"`
11. `wait 2`
12. `click_text "Import" Button #1`
13. `wait 20`
14. `shot columns`
15. `check_layout`
16. `expect "AWG to mm²"`

- Expected: a control or text containing `AWG to mm²`
- Saw: not found in the widget tree

![F-001](shots/187002-parts-table-awg-conductor-sizes-1366x768-02-finding-1.png)

### F-002 S3 `Conductor mm²` not on screen

Scenario `187002-parts-table-awg-conductor-sizes` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog qa/fixtures/parts/awg-terminals.csv`
4. `click_text File`
5. `wait 4`
6. `click_text "Import..."`
7. `wait 4`
8. `text "table"`
9. `wait 4`
10. `click_text "Import parts table"`
11. `wait 2`
12. `click_text "Import" Button #1`
13. `wait 20`
14. `shot columns`
15. `check_layout`
16. `expect "AWG to mm²"`
17. `click_text Rows Button`
18. `wait 10`
19. `shot rows`
20. `check_layout`
21. `expect "Conductor mm²"`

- Expected: a control or text containing `Conductor mm²`
- Saw: not found in the widget tree

![F-002](shots/187002-parts-table-awg-conductor-sizes-1366x768-04-finding-2.png)

### F-003 S3 `0.326 ... 5.261` not on screen

Scenario `187002-parts-table-awg-conductor-sizes` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog qa/fixtures/parts/awg-terminals.csv`
4. `click_text File`
5. `wait 4`
6. `click_text "Import..."`
7. `wait 4`
8. `text "table"`
9. `wait 4`
10. `click_text "Import parts table"`
11. `wait 2`
12. `click_text "Import" Button #1`
13. `wait 20`
14. `shot columns`
15. `check_layout`
16. `expect "AWG to mm²"`
17. `click_text Rows Button`
18. `wait 10`
19. `shot rows`
20. `check_layout`
21. `expect "Conductor mm²"`
22. `expect "0.326 ... 5.261"`

- Expected: a control or text containing `0.326 ... 5.261`
- Saw: not found in the widget tree

![F-003](shots/187002-parts-table-awg-conductor-sizes-1366x768-05-finding-3.png)

### F-004 S3 `up to 107.219` not on screen

Scenario `187002-parts-table-awg-conductor-sizes` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog qa/fixtures/parts/awg-terminals.csv`
4. `click_text File`
5. `wait 4`
6. `click_text "Import..."`
7. `wait 4`
8. `text "table"`
9. `wait 4`
10. `click_text "Import parts table"`
11. `wait 2`
12. `click_text "Import" Button #1`
13. `wait 20`
14. `shot columns`
15. `check_layout`
16. `expect "AWG to mm²"`
17. `click_text Rows Button`
18. `wait 10`
19. `shot rows`
20. `check_layout`
21. `expect "Conductor mm²"`
22. `expect "0.326 ... 5.261"`
23. `expect "up to 107.219"`

- Expected: a control or text containing `up to 107.219`
- Saw: not found in the widget tree

![F-004](shots/187002-parts-table-awg-conductor-sizes-1366x768-06-finding-4.png)

### F-005 S3 `3.309 ... 253.354` not on screen

Scenario `187002-parts-table-awg-conductor-sizes` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog qa/fixtures/parts/awg-terminals.csv`
4. `click_text File`
5. `wait 4`
6. `click_text "Import..."`
7. `wait 4`
8. `text "table"`
9. `wait 4`
10. `click_text "Import parts table"`
11. `wait 2`
12. `click_text "Import" Button #1`
13. `wait 20`
14. `shot columns`
15. `check_layout`
16. `expect "AWG to mm²"`
17. `click_text Rows Button`
18. `wait 10`
19. `shot rows`
20. `check_layout`
21. `expect "Conductor mm²"`
22. `expect "0.326 ... 5.261"`
23. `expect "up to 107.219"`
24. `expect "3.309 ... 253.354"`

- Expected: a control or text containing `3.309 ... 253.354`
- Saw: not found in the widget tree

![F-005](shots/187002-parts-table-awg-conductor-sizes-1366x768-07-finding-5.png)

### F-006 S3 `up to 2.081` not on screen

Scenario `187002-parts-table-awg-conductor-sizes` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog qa/fixtures/parts/awg-terminals.csv`
4. `click_text File`
5. `wait 4`
6. `click_text "Import..."`
7. `wait 4`
8. `text "table"`
9. `wait 4`
10. `click_text "Import parts table"`
11. `wait 2`
12. `click_text "Import" Button #1`
13. `wait 20`
14. `shot columns`
15. `check_layout`
16. `expect "AWG to mm²"`
17. `click_text Rows Button`
18. `wait 10`
19. `shot rows`
20. `check_layout`
21. `expect "Conductor mm²"`
22. `expect "0.326 ... 5.261"`
23. `expect "up to 107.219"`
24. `expect "3.309 ... 253.354"`
25. `expect "up to 2.081"`

- Expected: a control or text containing `up to 2.081`
- Saw: not found in the widget tree

![F-006](shots/187002-parts-table-awg-conductor-sizes-1366x768-08-finding-6.png)

### F-007 S3 step failed: click_text "Warning: Check this row" Button #2

Scenario `187002-parts-table-awg-conductor-sizes` at 1366x768. Kind: step.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog qa/fixtures/parts/awg-terminals.csv`
4. `click_text File`
5. `wait 4`
6. `click_text "Import..."`
7. `wait 4`
8. `text "table"`
9. `wait 4`
10. `click_text "Import parts table"`
11. `wait 2`
12. `click_text "Import" Button #1`
13. `wait 20`
14. `shot columns`
15. `check_layout`
16. `expect "AWG to mm²"`
17. `click_text Rows Button`
18. `wait 10`
19. `shot rows`
20. `check_layout`
21. `expect "Conductor mm²"`
22. `expect "0.326 ... 5.261"`
23. `expect "up to 107.219"`
24. `expect "3.309 ... 253.354"`
25. `expect "up to 2.081"`
26. `click_text "Warning: Check this row" Button #1`
27. `wait 6`
28. `expect "not an AWG size"`
29. `shot row-popover`
30. `click_text "Warning: Check this row" Button #1`
31. `wait 4`
32. `click_text "Warning: Check this row" Button #2`

- Expected: the step runs
- Saw: no enabled widget labelled `Warning: Check this row` (match 2)

![F-007](shots/187002-parts-table-awg-conductor-sizes-1366x768-10-finding-7.png)

### F-008 S3 `AWG to mm²` not on screen

Scenario `187002-parts-table-awg-conductor-sizes` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog qa/fixtures/parts/awg-terminals.csv`
4. `click_text File`
5. `wait 4`
6. `click_text "Import..."`
7. `wait 4`
8. `text "table"`
9. `wait 4`
10. `click_text "Import parts table"`
11. `wait 2`
12. `click_text "Import" Button #1`
13. `wait 20`
14. `shot columns`
15. `check_layout`
16. `expect "AWG to mm²"`

- Expected: a control or text containing `AWG to mm²`
- Saw: not found in the widget tree

![F-008](shots/187002-parts-table-awg-conductor-sizes-1920x1080-02-finding-8.png)

### F-009 S3 `Conductor mm²` not on screen

Scenario `187002-parts-table-awg-conductor-sizes` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog qa/fixtures/parts/awg-terminals.csv`
4. `click_text File`
5. `wait 4`
6. `click_text "Import..."`
7. `wait 4`
8. `text "table"`
9. `wait 4`
10. `click_text "Import parts table"`
11. `wait 2`
12. `click_text "Import" Button #1`
13. `wait 20`
14. `shot columns`
15. `check_layout`
16. `expect "AWG to mm²"`
17. `click_text Rows Button`
18. `wait 10`
19. `shot rows`
20. `check_layout`
21. `expect "Conductor mm²"`

- Expected: a control or text containing `Conductor mm²`
- Saw: not found in the widget tree

![F-009](shots/187002-parts-table-awg-conductor-sizes-1920x1080-04-finding-9.png)

### F-010 S3 `0.326 ... 5.261` not on screen

Scenario `187002-parts-table-awg-conductor-sizes` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog qa/fixtures/parts/awg-terminals.csv`
4. `click_text File`
5. `wait 4`
6. `click_text "Import..."`
7. `wait 4`
8. `text "table"`
9. `wait 4`
10. `click_text "Import parts table"`
11. `wait 2`
12. `click_text "Import" Button #1`
13. `wait 20`
14. `shot columns`
15. `check_layout`
16. `expect "AWG to mm²"`
17. `click_text Rows Button`
18. `wait 10`
19. `shot rows`
20. `check_layout`
21. `expect "Conductor mm²"`
22. `expect "0.326 ... 5.261"`

- Expected: a control or text containing `0.326 ... 5.261`
- Saw: not found in the widget tree

![F-010](shots/187002-parts-table-awg-conductor-sizes-1920x1080-05-finding-10.png)

### F-011 S3 `up to 107.219` not on screen

Scenario `187002-parts-table-awg-conductor-sizes` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog qa/fixtures/parts/awg-terminals.csv`
4. `click_text File`
5. `wait 4`
6. `click_text "Import..."`
7. `wait 4`
8. `text "table"`
9. `wait 4`
10. `click_text "Import parts table"`
11. `wait 2`
12. `click_text "Import" Button #1`
13. `wait 20`
14. `shot columns`
15. `check_layout`
16. `expect "AWG to mm²"`
17. `click_text Rows Button`
18. `wait 10`
19. `shot rows`
20. `check_layout`
21. `expect "Conductor mm²"`
22. `expect "0.326 ... 5.261"`
23. `expect "up to 107.219"`

- Expected: a control or text containing `up to 107.219`
- Saw: not found in the widget tree

![F-011](shots/187002-parts-table-awg-conductor-sizes-1920x1080-06-finding-11.png)

### F-012 S3 `3.309 ... 253.354` not on screen

Scenario `187002-parts-table-awg-conductor-sizes` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog qa/fixtures/parts/awg-terminals.csv`
4. `click_text File`
5. `wait 4`
6. `click_text "Import..."`
7. `wait 4`
8. `text "table"`
9. `wait 4`
10. `click_text "Import parts table"`
11. `wait 2`
12. `click_text "Import" Button #1`
13. `wait 20`
14. `shot columns`
15. `check_layout`
16. `expect "AWG to mm²"`
17. `click_text Rows Button`
18. `wait 10`
19. `shot rows`
20. `check_layout`
21. `expect "Conductor mm²"`
22. `expect "0.326 ... 5.261"`
23. `expect "up to 107.219"`
24. `expect "3.309 ... 253.354"`

- Expected: a control or text containing `3.309 ... 253.354`
- Saw: not found in the widget tree

![F-012](shots/187002-parts-table-awg-conductor-sizes-1920x1080-07-finding-12.png)

### F-013 S3 `up to 2.081` not on screen

Scenario `187002-parts-table-awg-conductor-sizes` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog qa/fixtures/parts/awg-terminals.csv`
4. `click_text File`
5. `wait 4`
6. `click_text "Import..."`
7. `wait 4`
8. `text "table"`
9. `wait 4`
10. `click_text "Import parts table"`
11. `wait 2`
12. `click_text "Import" Button #1`
13. `wait 20`
14. `shot columns`
15. `check_layout`
16. `expect "AWG to mm²"`
17. `click_text Rows Button`
18. `wait 10`
19. `shot rows`
20. `check_layout`
21. `expect "Conductor mm²"`
22. `expect "0.326 ... 5.261"`
23. `expect "up to 107.219"`
24. `expect "3.309 ... 253.354"`
25. `expect "up to 2.081"`

- Expected: a control or text containing `up to 2.081`
- Saw: not found in the widget tree

![F-013](shots/187002-parts-table-awg-conductor-sizes-1920x1080-08-finding-13.png)

### F-014 S3 step failed: click_text "Warning: Check this row" Button #2

Scenario `187002-parts-table-awg-conductor-sizes` at 1920x1080. Kind: step.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog qa/fixtures/parts/awg-terminals.csv`
4. `click_text File`
5. `wait 4`
6. `click_text "Import..."`
7. `wait 4`
8. `text "table"`
9. `wait 4`
10. `click_text "Import parts table"`
11. `wait 2`
12. `click_text "Import" Button #1`
13. `wait 20`
14. `shot columns`
15. `check_layout`
16. `expect "AWG to mm²"`
17. `click_text Rows Button`
18. `wait 10`
19. `shot rows`
20. `check_layout`
21. `expect "Conductor mm²"`
22. `expect "0.326 ... 5.261"`
23. `expect "up to 107.219"`
24. `expect "3.309 ... 253.354"`
25. `expect "up to 2.081"`
26. `click_text "Warning: Check this row" Button #1`
27. `wait 6`
28. `expect "not an AWG size"`
29. `shot row-popover`
30. `click_text "Warning: Check this row" Button #1`
31. `wait 4`
32. `click_text "Warning: Check this row" Button #2`

- Expected: the step runs
- Saw: no enabled widget labelled `Warning: Check this row` (match 2)

![F-014](shots/187002-parts-table-awg-conductor-sizes-1920x1080-10-finding-14.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
