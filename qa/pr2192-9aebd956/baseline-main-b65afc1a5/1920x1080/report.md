# KoperCAD QA run

Platform linux, window sizes 1920x1080. 2 run(s): 0 passed, 2 failed; 4 finding(s) (4 blocking, S1 to S3).

Program: `/tmp/s4/kopercad-main2`, built 1796207223 (unix time), source at git 697473b245.

> **WARNING: the program is older than the newest source file by 1186 s, it was built before the latest change** The pictures may not show the current code.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Parts imported from a table are found by Place from a list without a restart (187202-import-then-place-from-list) | Parts | 1366x768 | fail | F-001, F-002 | 3 |
| Parts imported from a table are found by Place from a list without a restart (187202-import-then-place-from-list) | Parts | 1920x1080 | fail | F-003, F-004 | 3 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Parts | 1366x768 | `not a part number or symbol` is on screen | shots/187202-import-then-place-from-list-1366x768-02-finding-1.png |
| F-002 | S3 | Parts | 1366x768 | `no symbol for this part` not on screen | shots/187202-import-then-place-from-list-1366x768-03-finding-2.png |
| F-003 | S3 | Parts | 1920x1080 | `not a part number or symbol` is on screen | shots/187202-import-then-place-from-list-1920x1080-02-finding-3.png |
| F-004 | S3 | Parts | 1920x1080 | `no symbol for this part` not on screen | shots/187202-import-then-place-from-list-1920x1080-03-finding-4.png |

### F-001 S3 `not a part number or symbol` is on screen

Scenario `187202-import-then-place-from-list` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text "place list"`
6. `wait 6`
7. `key Return`
8. `wait 10`
9. `text "EX-100"`
10. `wait 6`
11. `expect "not a part number or symbol"`
12. `key Escape`
13. `wait 6`
14. `answer_dialog qa/fixtures/parts/price-list-de.csv`
15. `click_text File`
16. `wait 4`
17. `click_text "Import..."`
18. `wait 4`
19. `text "table"`
20. `wait 4`
21. `click_text "Import parts table"`
22. `wait 2`
23. `click_text "Import" Button #1`
24. `wait 20`
25. `click_text "Add 4 parts to the catalog"`
26. `wait 20`
27. `key ctrl+k`
28. `wait 6`
29. `text "place list"`
30. `wait 6`
31. `key Return`
32. `wait 10`
33. `text "EX-100"`
34. `wait 10`
35. `shot place-list`
36. `expect_not "not a part number or symbol"`

- Expected: nothing containing `not a part number or symbol`
- Saw: found in the widget tree

![F-001](shots/187202-import-then-place-from-list-1366x768-02-finding-1.png)

### F-002 S3 `no symbol for this part` not on screen

Scenario `187202-import-then-place-from-list` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text "place list"`
6. `wait 6`
7. `key Return`
8. `wait 10`
9. `text "EX-100"`
10. `wait 6`
11. `expect "not a part number or symbol"`
12. `key Escape`
13. `wait 6`
14. `answer_dialog qa/fixtures/parts/price-list-de.csv`
15. `click_text File`
16. `wait 4`
17. `click_text "Import..."`
18. `wait 4`
19. `text "table"`
20. `wait 4`
21. `click_text "Import parts table"`
22. `wait 2`
23. `click_text "Import" Button #1`
24. `wait 20`
25. `click_text "Add 4 parts to the catalog"`
26. `wait 20`
27. `key ctrl+k`
28. `wait 6`
29. `text "place list"`
30. `wait 6`
31. `key Return`
32. `wait 10`
33. `text "EX-100"`
34. `wait 10`
35. `shot place-list`
36. `expect_not "not a part number or symbol"`
37. `expect "no symbol for this part"`

- Expected: a control or text containing `no symbol for this part`
- Saw: not found in the widget tree

![F-002](shots/187202-import-then-place-from-list-1366x768-03-finding-2.png)

### F-003 S3 `not a part number or symbol` is on screen

Scenario `187202-import-then-place-from-list` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text "place list"`
6. `wait 6`
7. `key Return`
8. `wait 10`
9. `text "EX-100"`
10. `wait 6`
11. `expect "not a part number or symbol"`
12. `key Escape`
13. `wait 6`
14. `answer_dialog qa/fixtures/parts/price-list-de.csv`
15. `click_text File`
16. `wait 4`
17. `click_text "Import..."`
18. `wait 4`
19. `text "table"`
20. `wait 4`
21. `click_text "Import parts table"`
22. `wait 2`
23. `click_text "Import" Button #1`
24. `wait 20`
25. `click_text "Add 4 parts to the catalog"`
26. `wait 20`
27. `key ctrl+k`
28. `wait 6`
29. `text "place list"`
30. `wait 6`
31. `key Return`
32. `wait 10`
33. `text "EX-100"`
34. `wait 10`
35. `shot place-list`
36. `expect_not "not a part number or symbol"`

- Expected: nothing containing `not a part number or symbol`
- Saw: found in the widget tree

![F-003](shots/187202-import-then-place-from-list-1920x1080-02-finding-3.png)

### F-004 S3 `no symbol for this part` not on screen

Scenario `187202-import-then-place-from-list` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text "place list"`
6. `wait 6`
7. `key Return`
8. `wait 10`
9. `text "EX-100"`
10. `wait 6`
11. `expect "not a part number or symbol"`
12. `key Escape`
13. `wait 6`
14. `answer_dialog qa/fixtures/parts/price-list-de.csv`
15. `click_text File`
16. `wait 4`
17. `click_text "Import..."`
18. `wait 4`
19. `text "table"`
20. `wait 4`
21. `click_text "Import parts table"`
22. `wait 2`
23. `click_text "Import" Button #1`
24. `wait 20`
25. `click_text "Add 4 parts to the catalog"`
26. `wait 20`
27. `key ctrl+k`
28. `wait 6`
29. `text "place list"`
30. `wait 6`
31. `key Return`
32. `wait 10`
33. `text "EX-100"`
34. `wait 10`
35. `shot place-list`
36. `expect_not "not a part number or symbol"`
37. `expect "no symbol for this part"`

- Expected: a control or text containing `no symbol for this part`
- Saw: not found in the widget tree

![F-004](shots/187202-import-then-place-from-list-1920x1080-03-finding-4.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
