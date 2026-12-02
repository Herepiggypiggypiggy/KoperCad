# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 0 passed, 2 failed; 2 finding(s) (2 blocking, S1 to S3).

Program: `/tmp/kc-target-main/debug/kopercad`, built 1796220702 (unix time), source at git 3bcc405e56.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Parts table import: a list with only a description still gets the coil voltage its text states (188002-table-import-description-states-coil-voltage) | Parts | 1366x768 | fail | F-001 | 2 |
| Parts table import: a list with only a description still gets the coil voltage its text states (188002-table-import-description-states-coil-voltage) | Parts | 1920x1080 | fail | F-002 | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Parts | 1366x768 | `Coil voltage 2/2` not on screen | shots/188002-table-import-description-states-coil-voltage-1366x768-02-finding-1.png |
| F-002 | S3 | Parts | 1920x1080 | `Coil voltage 2/2` not on screen | shots/188002-table-import-description-states-coil-voltage-1920x1080-02-finding-2.png |

### F-001 S3 `Coil voltage 2/2` not on screen

Scenario `188002-table-import-description-states-coil-voltage` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog qa/fixtures/parts/description-only.csv`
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
14. `click_text Rows Button`
15. `wait 10`
16. `shot rows`
17. `check_layout`
18. `expect "Coil voltage 2/2"`

- Expected: a control or text containing `Coil voltage 2/2`
- Saw: not found in the widget tree

![F-001](shots/188002-table-import-description-states-coil-voltage-1366x768-02-finding-1.png)

### F-002 S3 `Coil voltage 2/2` not on screen

Scenario `188002-table-import-description-states-coil-voltage` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog qa/fixtures/parts/description-only.csv`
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
14. `click_text Rows Button`
15. `wait 10`
16. `shot rows`
17. `check_layout`
18. `expect "Coil voltage 2/2"`

- Expected: a control or text containing `Coil voltage 2/2`
- Saw: not found in the widget tree

![F-002](shots/188002-table-import-description-states-coil-voltage-1920x1080-02-finding-2.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
