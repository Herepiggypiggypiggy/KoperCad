# KoperCAD QA run

Platform linux, window sizes 1920x1080. 2 run(s): 0 passed, 2 failed; 5 finding(s) (4 blocking, S1 to S3).

Program: `/tmp/s4/app-cm`, built 1796214062 (unix time), source at git 511e6638f7.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| A user catalog with one unreadable part says which part (187501-catalog-error-names-the-bad-part) | Parts | 1366x768 | fail | F-001, F-002 | 3 |
| A user catalog with one unreadable part says which part (187501-catalog-error-names-the-bad-part) | Parts | 1920x1080 | fail | F-003, F-004, F-005 | 4 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Parts | 1366x768 | `WEIRD-2` not on screen | shots/187501-catalog-error-names-the-bad-part-1366x768-02-finding-1.png |
| F-002 | S3 | Parts | 1366x768 | `part 2 of 3` not on screen | shots/187501-catalog-error-names-the-bad-part-1366x768-03-finding-2.png |
| F-003 | S3 | Parts | 1920x1080 | `WEIRD-2` not on screen | shots/187501-catalog-error-names-the-bad-part-1920x1080-02-finding-3.png |
| F-004 | S3 | Parts | 1920x1080 | `part 2 of 3` not on screen | shots/187501-catalog-error-names-the-bad-part-1920x1080-03-finding-4.png |
| F-005 | S4 | Parts | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/187501-catalog-error-names-the-bad-part-1920x1080-04-finding-5.png |

### F-001 S3 `WEIRD-2` not on screen

Scenario `187501-catalog-error-names-the-bad-part` at 1366x768. Kind: expect.

Steps:

1. `user_catalog qa/fixtures/catalog-one-bad-part.json`
2. `open_starter_example`
3. `wait 20`
4. `key ctrl+k`
5. `text parts`
6. `wait 10`
7. `key Return`
8. `wait 20`
9. `shot parts-window`
10. `expect "WEIRD-2"`

- Expected: a control or text containing `WEIRD-2`
- Saw: not found in the widget tree

![F-001](shots/187501-catalog-error-names-the-bad-part-1366x768-02-finding-1.png)

### F-002 S3 `part 2 of 3` not on screen

Scenario `187501-catalog-error-names-the-bad-part` at 1366x768. Kind: expect.

Steps:

1. `user_catalog qa/fixtures/catalog-one-bad-part.json`
2. `open_starter_example`
3. `wait 20`
4. `key ctrl+k`
5. `text parts`
6. `wait 10`
7. `key Return`
8. `wait 20`
9. `shot parts-window`
10. `expect "WEIRD-2"`
11. `expect "part 2 of 3"`

- Expected: a control or text containing `part 2 of 3`
- Saw: not found in the widget tree

![F-002](shots/187501-catalog-error-names-the-bad-part-1366x768-03-finding-2.png)

### F-003 S3 `WEIRD-2` not on screen

Scenario `187501-catalog-error-names-the-bad-part` at 1920x1080. Kind: expect.

Steps:

1. `user_catalog qa/fixtures/catalog-one-bad-part.json`
2. `open_starter_example`
3. `wait 20`
4. `key ctrl+k`
5. `text parts`
6. `wait 10`
7. `key Return`
8. `wait 20`
9. `shot parts-window`
10. `expect "WEIRD-2"`

- Expected: a control or text containing `WEIRD-2`
- Saw: not found in the widget tree

![F-003](shots/187501-catalog-error-names-the-bad-part-1920x1080-02-finding-3.png)

### F-004 S3 `part 2 of 3` not on screen

Scenario `187501-catalog-error-names-the-bad-part` at 1920x1080. Kind: expect.

Steps:

1. `user_catalog qa/fixtures/catalog-one-bad-part.json`
2. `open_starter_example`
3. `wait 20`
4. `key ctrl+k`
5. `text parts`
6. `wait 10`
7. `key Return`
8. `wait 20`
9. `shot parts-window`
10. `expect "WEIRD-2"`
11. `expect "part 2 of 3"`

- Expected: a control or text containing `part 2 of 3`
- Saw: not found in the widget tree

![F-004](shots/187501-catalog-error-names-the-bad-part-1920x1080-03-finding-4.png)

### F-005 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `187501-catalog-error-names-the-bad-part` at 1920x1080. Kind: layout-maybe.

Steps:

1. `user_catalog qa/fixtures/catalog-one-bad-part.json`
2. `open_starter_example`
3. `wait 20`
4. `key ctrl+k`
5. `text parts`
6. `wait 10`
7. `key Return`
8. `wait 20`
9. `shot parts-window`
10. `expect "WEIRD-2"`
11. `expect "part 2 of 3"`
12. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Review'

![F-005](shots/187501-catalog-error-names-the-bad-part-1920x1080-04-finding-5.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
