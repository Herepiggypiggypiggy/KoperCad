# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 0 passed, 2 failed; 8 finding(s) (8 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796141964 (unix time), source at git 2e45d0a191.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Place rules: Edit as text with partial or empty text keeps the other values, é keeps focus (187101-place-rules-text-partial-keeps-values) | Cabinet | 1366x768 | fail | F-001, F-002, F-003, F-004 | 8 |
| Place rules: Edit as text with partial or empty text keeps the other values, é keeps focus (187101-place-rules-text-partial-keeps-values) | Cabinet | 1920x1080 | fail | F-005, F-006, F-007, F-008 | 8 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Cabinet | 1366x768 | `From a power loss of` not on screen | shots/187101-place-rules-text-partial-keeps-values-1366x768-03-finding-1.png |
| F-002 | S3 | Cabinet | 1366x768 | `Circuit breakers` not on screen | shots/187101-place-rules-text-partial-keeps-values-1366x768-04-finding-2.png |
| F-003 | S3 | Cabinet | 1366x768 | `From a power loss of` not on screen | shots/187101-place-rules-text-partial-keeps-values-1366x768-06-finding-3.png |
| F-004 | S3 | Cabinet | 1366x768 | `Circuit breakers` not on screen | shots/187101-place-rules-text-partial-keeps-values-1366x768-07-finding-4.png |
| F-005 | S3 | Cabinet | 1920x1080 | `From a power loss of` not on screen | shots/187101-place-rules-text-partial-keeps-values-1920x1080-03-finding-5.png |
| F-006 | S3 | Cabinet | 1920x1080 | `Circuit breakers` not on screen | shots/187101-place-rules-text-partial-keeps-values-1920x1080-04-finding-6.png |
| F-007 | S3 | Cabinet | 1920x1080 | `From a power loss of` not on screen | shots/187101-place-rules-text-partial-keeps-values-1920x1080-06-finding-7.png |
| F-008 | S3 | Cabinet | 1920x1080 | `Circuit breakers` not on screen | shots/187101-place-rules-text-partial-keeps-values-1920x1080-07-finding-8.png |

### F-001 S3 `From a power loss of` not on screen

Scenario `187101-place-rules-text-partial-keeps-values` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-unplaced-plate.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Rules"`
6. `wait 10`
7. `scroll 1150 450 -2500`
8. `scroll 1700 600 -2500`
9. `wait_s 1`
10. `click_text "Edit as text"`
11. `wait 10`
12. `scroll 1150 450 -2500`
13. `scroll 1700 600 -2500`
14. `wait_s 1`
15. `shot text-open`
16. `click_text "row_gap"`
17. `key ctrl+a`
18. `text gap 5`
19. `wait 10`
20. `shot partial-text`
21. `expect "From a power loss of"`

- Expected: a control or text containing `From a power loss of`
- Saw: not found in the widget tree

![F-001](shots/187101-place-rules-text-partial-keeps-values-1366x768-03-finding-1.png)

### F-002 S3 `Circuit breakers` not on screen

Scenario `187101-place-rules-text-partial-keeps-values` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-unplaced-plate.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Rules"`
6. `wait 10`
7. `scroll 1150 450 -2500`
8. `scroll 1700 600 -2500`
9. `wait_s 1`
10. `click_text "Edit as text"`
11. `wait 10`
12. `scroll 1150 450 -2500`
13. `scroll 1700 600 -2500`
14. `wait_s 1`
15. `shot text-open`
16. `click_text "row_gap"`
17. `key ctrl+a`
18. `text gap 5`
19. `wait 10`
20. `shot partial-text`
21. `expect "From a power loss of"`
22. `expect "Circuit breakers"`

- Expected: a control or text containing `Circuit breakers`
- Saw: not found in the widget tree

![F-002](shots/187101-place-rules-text-partial-keeps-values-1366x768-04-finding-2.png)

### F-003 S3 `From a power loss of` not on screen

Scenario `187101-place-rules-text-partial-keeps-values` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-unplaced-plate.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Rules"`
6. `wait 10`
7. `scroll 1150 450 -2500`
8. `scroll 1700 600 -2500`
9. `wait_s 1`
10. `click_text "Edit as text"`
11. `wait 10`
12. `scroll 1150 450 -2500`
13. `scroll 1700 600 -2500`
14. `wait_s 1`
15. `shot text-open`
16. `click_text "row_gap"`
17. `key ctrl+a`
18. `text gap 5`
19. `wait 10`
20. `shot partial-text`
21. `expect "From a power loss of"`
22. `expect "Circuit breakers"`
23. `key ctrl+a`
24. `key Delete`
25. `wait 10`
26. `shot emptied-box`
27. `expect "From a power loss of"`

- Expected: a control or text containing `From a power loss of`
- Saw: not found in the widget tree

![F-003](shots/187101-place-rules-text-partial-keeps-values-1366x768-06-finding-3.png)

### F-004 S3 `Circuit breakers` not on screen

Scenario `187101-place-rules-text-partial-keeps-values` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-unplaced-plate.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Rules"`
6. `wait 10`
7. `scroll 1150 450 -2500`
8. `scroll 1700 600 -2500`
9. `wait_s 1`
10. `click_text "Edit as text"`
11. `wait 10`
12. `scroll 1150 450 -2500`
13. `scroll 1700 600 -2500`
14. `wait_s 1`
15. `shot text-open`
16. `click_text "row_gap"`
17. `key ctrl+a`
18. `text gap 5`
19. `wait 10`
20. `shot partial-text`
21. `expect "From a power loss of"`
22. `expect "Circuit breakers"`
23. `key ctrl+a`
24. `key Delete`
25. `wait 10`
26. `shot emptied-box`
27. `expect "From a power loss of"`
28. `expect "Circuit breakers"`

- Expected: a control or text containing `Circuit breakers`
- Saw: not found in the widget tree

![F-004](shots/187101-place-rules-text-partial-keeps-values-1366x768-07-finding-4.png)

### F-005 S3 `From a power loss of` not on screen

Scenario `187101-place-rules-text-partial-keeps-values` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-unplaced-plate.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Rules"`
6. `wait 10`
7. `scroll 1150 450 -2500`
8. `scroll 1700 600 -2500`
9. `wait_s 1`
10. `click_text "Edit as text"`
11. `wait 10`
12. `scroll 1150 450 -2500`
13. `scroll 1700 600 -2500`
14. `wait_s 1`
15. `shot text-open`
16. `click_text "row_gap"`
17. `key ctrl+a`
18. `text gap 5`
19. `wait 10`
20. `shot partial-text`
21. `expect "From a power loss of"`

- Expected: a control or text containing `From a power loss of`
- Saw: not found in the widget tree

![F-005](shots/187101-place-rules-text-partial-keeps-values-1920x1080-03-finding-5.png)

### F-006 S3 `Circuit breakers` not on screen

Scenario `187101-place-rules-text-partial-keeps-values` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-unplaced-plate.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Rules"`
6. `wait 10`
7. `scroll 1150 450 -2500`
8. `scroll 1700 600 -2500`
9. `wait_s 1`
10. `click_text "Edit as text"`
11. `wait 10`
12. `scroll 1150 450 -2500`
13. `scroll 1700 600 -2500`
14. `wait_s 1`
15. `shot text-open`
16. `click_text "row_gap"`
17. `key ctrl+a`
18. `text gap 5`
19. `wait 10`
20. `shot partial-text`
21. `expect "From a power loss of"`
22. `expect "Circuit breakers"`

- Expected: a control or text containing `Circuit breakers`
- Saw: not found in the widget tree

![F-006](shots/187101-place-rules-text-partial-keeps-values-1920x1080-04-finding-6.png)

### F-007 S3 `From a power loss of` not on screen

Scenario `187101-place-rules-text-partial-keeps-values` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-unplaced-plate.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Rules"`
6. `wait 10`
7. `scroll 1150 450 -2500`
8. `scroll 1700 600 -2500`
9. `wait_s 1`
10. `click_text "Edit as text"`
11. `wait 10`
12. `scroll 1150 450 -2500`
13. `scroll 1700 600 -2500`
14. `wait_s 1`
15. `shot text-open`
16. `click_text "row_gap"`
17. `key ctrl+a`
18. `text gap 5`
19. `wait 10`
20. `shot partial-text`
21. `expect "From a power loss of"`
22. `expect "Circuit breakers"`
23. `key ctrl+a`
24. `key Delete`
25. `wait 10`
26. `shot emptied-box`
27. `expect "From a power loss of"`

- Expected: a control or text containing `From a power loss of`
- Saw: not found in the widget tree

![F-007](shots/187101-place-rules-text-partial-keeps-values-1920x1080-06-finding-7.png)

### F-008 S3 `Circuit breakers` not on screen

Scenario `187101-place-rules-text-partial-keeps-values` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-unplaced-plate.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Rules"`
6. `wait 10`
7. `scroll 1150 450 -2500`
8. `scroll 1700 600 -2500`
9. `wait_s 1`
10. `click_text "Edit as text"`
11. `wait 10`
12. `scroll 1150 450 -2500`
13. `scroll 1700 600 -2500`
14. `wait_s 1`
15. `shot text-open`
16. `click_text "row_gap"`
17. `key ctrl+a`
18. `text gap 5`
19. `wait 10`
20. `shot partial-text`
21. `expect "From a power loss of"`
22. `expect "Circuit breakers"`
23. `key ctrl+a`
24. `key Delete`
25. `wait 10`
26. `shot emptied-box`
27. `expect "From a power loss of"`
28. `expect "Circuit breakers"`

- Expected: a control or text containing `Circuit breakers`
- Saw: not found in the widget tree

![F-008](shots/187101-place-rules-text-partial-keeps-values-1920x1080-07-finding-8.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
