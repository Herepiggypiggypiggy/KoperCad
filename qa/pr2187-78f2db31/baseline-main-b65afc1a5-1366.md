# KoperCAD QA run

Platform linux, window sizes 1366x768. 2 run(s): 0 passed, 2 failed; 5 finding(s) (4 blocking, S1 to S3).

Program: `/tmp/s4/kopercad-main2`, built 1796207223 (unix time), source at git 08d4c285d1.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Parts: Add CAD files does not take an executable, even one named like an article (187201-add-cad-files-refuses-an-exe) | Parts | 1366x768 | fail | F-001, F-002 | 3 |
| Parts: Add CAD files does not take an executable, even one named like an article (187201-add-cad-files-refuses-an-exe) | Parts | 1920x1080 | fail | F-003, F-004, F-005 | 4 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Parts | 1366x768 | `this kind of file is not stored` not on screen | shots/187201-add-cad-files-refuses-an-exe-1366x768-01-finding-1.png |
| F-002 | S3 | Parts | 1366x768 | `Checked` is on screen | shots/187201-add-cad-files-refuses-an-exe-1366x768-02-finding-2.png |
| F-003 | S3 | Parts | 1920x1080 | `this kind of file is not stored` not on screen | shots/187201-add-cad-files-refuses-an-exe-1920x1080-01-finding-3.png |
| F-004 | S3 | Parts | 1920x1080 | `Checked` is on screen | shots/187201-add-cad-files-refuses-an-exe-1920x1080-02-finding-4.png |
| F-005 | S4 | Parts | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/187201-add-cad-files-refuses-an-exe-1920x1080-04-finding-5.png |

### F-001 S3 `this kind of file is not stored` not on screen

Scenario `187201-add-cad-files-refuses-an-exe` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text "parts"`
5. `wait 10`
6. `key Return`
7. `wait 20`
8. `answer_dialog qa/fixtures/parts/cad/3RT2016-1AP01.exe`
9. `click_text "Add CAD files"`
10. `wait 30`
11. `expect "Add CAD files"`
12. `expect "3RT2016-1AP01.exe"`
13. `expect "this kind of file is not stored"`

- Expected: a control or text containing `this kind of file is not stored`
- Saw: not found in the widget tree

![F-001](shots/187201-add-cad-files-refuses-an-exe-1366x768-01-finding-1.png)

### F-002 S3 `Checked` is on screen

Scenario `187201-add-cad-files-refuses-an-exe` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text "parts"`
5. `wait 10`
6. `key Return`
7. `wait 20`
8. `answer_dialog qa/fixtures/parts/cad/3RT2016-1AP01.exe`
9. `click_text "Add CAD files"`
10. `wait 30`
11. `expect "Add CAD files"`
12. `expect "3RT2016-1AP01.exe"`
13. `expect "this kind of file is not stored"`
14. `expect_not "Checked"`

- Expected: nothing containing `Checked`
- Saw: found in the widget tree

![F-002](shots/187201-add-cad-files-refuses-an-exe-1366x768-02-finding-2.png)

### F-003 S3 `this kind of file is not stored` not on screen

Scenario `187201-add-cad-files-refuses-an-exe` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text "parts"`
5. `wait 10`
6. `key Return`
7. `wait 20`
8. `answer_dialog qa/fixtures/parts/cad/3RT2016-1AP01.exe`
9. `click_text "Add CAD files"`
10. `wait 30`
11. `expect "Add CAD files"`
12. `expect "3RT2016-1AP01.exe"`
13. `expect "this kind of file is not stored"`

- Expected: a control or text containing `this kind of file is not stored`
- Saw: not found in the widget tree

![F-003](shots/187201-add-cad-files-refuses-an-exe-1920x1080-01-finding-3.png)

### F-004 S3 `Checked` is on screen

Scenario `187201-add-cad-files-refuses-an-exe` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text "parts"`
5. `wait 10`
6. `key Return`
7. `wait 20`
8. `answer_dialog qa/fixtures/parts/cad/3RT2016-1AP01.exe`
9. `click_text "Add CAD files"`
10. `wait 30`
11. `expect "Add CAD files"`
12. `expect "3RT2016-1AP01.exe"`
13. `expect "this kind of file is not stored"`
14. `expect_not "Checked"`

- Expected: nothing containing `Checked`
- Saw: found in the widget tree

![F-004](shots/187201-add-cad-files-refuses-an-exe-1920x1080-02-finding-4.png)

### F-005 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `187201-add-cad-files-refuses-an-exe` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text "parts"`
5. `wait 10`
6. `key Return`
7. `wait 20`
8. `answer_dialog qa/fixtures/parts/cad/3RT2016-1AP01.exe`
9. `click_text "Add CAD files"`
10. `wait 30`
11. `expect "Add CAD files"`
12. `expect "3RT2016-1AP01.exe"`
13. `expect "this kind of file is not stored"`
14. `expect_not "Checked"`
15. `shot exe-refused`
16. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Review'

![F-005](shots/187201-add-cad-files-refuses-an-exe-1920x1080-04-finding-5.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
