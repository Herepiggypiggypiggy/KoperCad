# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 0 passed, 2 failed; 6 finding(s) (4 blocking, S1 to S3).

Program: `/tmp/kc-target-main/debug/kopercad`, built 1796222897 (unix time), source at git f862ea57f2.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Add CAD files: a file named 3RT2016-1AP01X is not Checked against 3RT2016-1AP01 (188003-cad-file-with-extra-characters-is-not-checked) | Parts | 1366x768 | fail | F-001, F-002, F-003 | 4 |
| Add CAD files: a file named 3RT2016-1AP01X is not Checked against 3RT2016-1AP01 (188003-cad-file-with-extra-characters-is-not-checked) | Parts | 1920x1080 | fail | F-004, F-005, F-006 | 4 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Parts | 1366x768 | `Probably this part` not on screen | shots/188003-cad-file-with-extra-characters-is-not-checked-1366x768-01-finding-1.png |
| F-002 | S3 | Parts | 1366x768 | `goes on` not on screen | shots/188003-cad-file-with-extra-characters-is-not-checked-1366x768-02-finding-2.png |
| F-003 | S4 | Parts | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/188003-cad-file-with-extra-characters-is-not-checked-1366x768-04-finding-3.png |
| F-004 | S3 | Parts | 1920x1080 | `Probably this part` not on screen | shots/188003-cad-file-with-extra-characters-is-not-checked-1920x1080-01-finding-4.png |
| F-005 | S3 | Parts | 1920x1080 | `goes on` not on screen | shots/188003-cad-file-with-extra-characters-is-not-checked-1920x1080-02-finding-5.png |
| F-006 | S4 | Parts | 1920x1080 | 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/188003-cad-file-with-extra-characters-is-not-checked-1920x1080-04-finding-6.png |

### F-001 S3 `Probably this part` not on screen

Scenario `188003-cad-file-with-extra-characters-is-not-checked` at 1366x768. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+k`
3. `text "parts"`
4. `wait 10`
5. `key Return`
6. `wait 20`
7. `answer_dialog qa/fixtures/parts/cad/3RT2016-1AP01X.stp`
8. `click_text "Add CAD files"`
9. `wait 30`
10. `expect "Add CAD files"`
11. `expect "Probably this part"`

- Expected: a control or text containing `Probably this part`
- Saw: not found in the widget tree

![F-001](shots/188003-cad-file-with-extra-characters-is-not-checked-1366x768-01-finding-1.png)

### F-002 S3 `goes on` not on screen

Scenario `188003-cad-file-with-extra-characters-is-not-checked` at 1366x768. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+k`
3. `text "parts"`
4. `wait 10`
5. `key Return`
6. `wait 20`
7. `answer_dialog qa/fixtures/parts/cad/3RT2016-1AP01X.stp`
8. `click_text "Add CAD files"`
9. `wait 30`
10. `expect "Add CAD files"`
11. `expect "Probably this part"`
12. `expect "goes on"`

- Expected: a control or text containing `goes on`
- Saw: not found in the widget tree

![F-002](shots/188003-cad-file-with-extra-characters-is-not-checked-1366x768-02-finding-2.png)

### F-003 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `188003-cad-file-with-extra-characters-is-not-checked` at 1366x768. Kind: layout-maybe.

Steps:

1. `fresh`
2. `key ctrl+k`
3. `text "parts"`
4. `wait 10`
5. `key Return`
6. `wait 20`
7. `answer_dialog qa/fixtures/parts/cad/3RT2016-1AP01X.stp`
8. `click_text "Add CAD files"`
9. `wait 30`
10. `expect "Add CAD files"`
11. `expect "Probably this part"`
12. `expect "goes on"`
13. `shot matched`
14. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Open project…' over 'Help'; 'Open project…' over 'Siemens 3RT2016-1AP01'; 'Try the fast keys' over 'Import ticked'; 'Try the fast keys' over 'Tick all probable'; 'Try the fast keys' over 'Close'

![F-003](shots/188003-cad-file-with-extra-characters-is-not-checked-1366x768-04-finding-3.png)

### F-004 S3 `Probably this part` not on screen

Scenario `188003-cad-file-with-extra-characters-is-not-checked` at 1920x1080. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+k`
3. `text "parts"`
4. `wait 10`
5. `key Return`
6. `wait 20`
7. `answer_dialog qa/fixtures/parts/cad/3RT2016-1AP01X.stp`
8. `click_text "Add CAD files"`
9. `wait 30`
10. `expect "Add CAD files"`
11. `expect "Probably this part"`

- Expected: a control or text containing `Probably this part`
- Saw: not found in the widget tree

![F-004](shots/188003-cad-file-with-extra-characters-is-not-checked-1920x1080-01-finding-4.png)

### F-005 S3 `goes on` not on screen

Scenario `188003-cad-file-with-extra-characters-is-not-checked` at 1920x1080. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+k`
3. `text "parts"`
4. `wait 10`
5. `key Return`
6. `wait 20`
7. `answer_dialog qa/fixtures/parts/cad/3RT2016-1AP01X.stp`
8. `click_text "Add CAD files"`
9. `wait 30`
10. `expect "Add CAD files"`
11. `expect "Probably this part"`
12. `expect "goes on"`

- Expected: a control or text containing `goes on`
- Saw: not found in the widget tree

![F-005](shots/188003-cad-file-with-extra-characters-is-not-checked-1920x1080-02-finding-5.png)

### F-006 S4 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `188003-cad-file-with-extra-characters-is-not-checked` at 1920x1080. Kind: layout-maybe.

Steps:

1. `fresh`
2. `key ctrl+k`
3. `text "parts"`
4. `wait 10`
5. `key Return`
6. `wait 20`
7. `answer_dialog qa/fixtures/parts/cad/3RT2016-1AP01X.stp`
8. `click_text "Add CAD files"`
9. `wait 30`
10. `expect "Add CAD files"`
11. `expect "Probably this part"`
12. `expect "goes on"`
13. `shot matched`
14. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Help'; 'Open example' over 'Import ticked'; 'Open example' over 'Tick all probable'; 'Open example' over 'Close'

![F-006](shots/188003-cad-file-with-extra-characters-is-not-checked-1920x1080-04-finding-6.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
