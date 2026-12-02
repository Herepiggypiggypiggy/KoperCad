# KoperCAD QA run

Platform linux, window sizes 1920x1080. 2 run(s): 0 passed, 2 failed; 3 finding(s) (2 blocking, S1 to S3).

Program: `/tmp/s4/app-pm`, built 1796212966 (unix time), source at git fe735a6a75.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Importing a catalog file without a price keeps the price already there (187401-reimport-without-price-keeps-the-price) | Parts | 1366x768 | fail | F-001 | 3 |
| Importing a catalog file without a price keeps the price already there (187401-reimport-without-price-keeps-the-price) | Parts | 1920x1080 | fail | F-002, F-003 | 4 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Parts | 1366x768 | `List price` not on screen | shots/187401-reimport-without-price-keeps-the-price-1366x768-02-finding-1.png |
| F-002 | S3 | Parts | 1920x1080 | `List price` not on screen | shots/187401-reimport-without-price-keeps-the-price-1920x1080-02-finding-2.png |
| F-003 | S4 | Parts | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/187401-reimport-without-price-keeps-the-price-1920x1080-04-finding-3.png |

### F-001 S3 `List price` not on screen

Scenario `187401-reimport-without-price-keeps-the-price` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text "parts"`
5. `wait 10`
6. `key Return`
7. `wait 20`
8. `answer_dialog qa/fixtures/parts/bmecat-reprice/1-with-price.xml`
9. `click_text "More"`
10. `wait 6`
11. `click_text "Import catalog files"`
12. `wait 40`
13. `click_text "Close"`
14. `wait 10`
15. `answer_dialog qa/fixtures/parts/bmecat-reprice/2-without-price.xml`
16. `click_text "More"`
17. `wait 6`
18. `click_text "Import catalog files"`
19. `wait 40`
20. `shot second-import`
21. `click_text "Close"`
22. `wait 10`
23. `click 180 168`
24. `text "RP-100"`
25. `wait 20`
26. `click_text "Example Maker"`
27. `wait 20`
28. `expect "List price"`

- Expected: a control or text containing `List price`
- Saw: not found in the widget tree

![F-001](shots/187401-reimport-without-price-keeps-the-price-1366x768-02-finding-1.png)

### F-002 S3 `List price` not on screen

Scenario `187401-reimport-without-price-keeps-the-price` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text "parts"`
5. `wait 10`
6. `key Return`
7. `wait 20`
8. `answer_dialog qa/fixtures/parts/bmecat-reprice/1-with-price.xml`
9. `click_text "More"`
10. `wait 6`
11. `click_text "Import catalog files"`
12. `wait 40`
13. `click_text "Close"`
14. `wait 10`
15. `answer_dialog qa/fixtures/parts/bmecat-reprice/2-without-price.xml`
16. `click_text "More"`
17. `wait 6`
18. `click_text "Import catalog files"`
19. `wait 40`
20. `shot second-import`
21. `click_text "Close"`
22. `wait 10`
23. `click 180 168`
24. `text "RP-100"`
25. `wait 20`
26. `click_text "Example Maker"`
27. `wait 20`
28. `expect "List price"`

- Expected: a control or text containing `List price`
- Saw: not found in the widget tree

![F-002](shots/187401-reimport-without-price-keeps-the-price-1920x1080-02-finding-2.png)

### F-003 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `187401-reimport-without-price-keeps-the-price` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text "parts"`
5. `wait 10`
6. `key Return`
7. `wait 20`
8. `answer_dialog qa/fixtures/parts/bmecat-reprice/1-with-price.xml`
9. `click_text "More"`
10. `wait 6`
11. `click_text "Import catalog files"`
12. `wait 40`
13. `click_text "Close"`
14. `wait 10`
15. `answer_dialog qa/fixtures/parts/bmecat-reprice/2-without-price.xml`
16. `click_text "More"`
17. `wait 6`
18. `click_text "Import catalog files"`
19. `wait 40`
20. `shot second-import`
21. `click_text "Close"`
22. `wait 10`
23. `click 180 168`
24. `text "RP-100"`
25. `wait 20`
26. `click_text "Example Maker"`
27. `wait 20`
28. `expect "List price"`
29. `expect "newer file"`
30. `shot part-detail`
31. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Review (1)'

![F-003](shots/187401-reimport-without-price-keeps-the-price-1920x1080-04-finding-3.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
