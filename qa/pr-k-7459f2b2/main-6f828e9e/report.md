# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 0 passed, 2 failed; 4 finding(s) (4 blocking, S1 to S3).

Program: `/tmp/kc-target-main/debug/kopercad`, built 1796222897 (unix time), source at git 6f828e9e6a.

> **WARNING: the program is older than the HEAD commit by 505 s, rebuild before testing** The pictures may not show the current code.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Commissioning: a field results file from a newer KoperCAD says so in words (188004-field-import-newer-file-says-so) | Commissioning | 1366x768 | fail | F-001, F-002 | 3 |
| Commissioning: a field results file from a newer KoperCAD says so in words (188004-field-import-newer-file-says-so) | Commissioning | 1920x1080 | fail | F-003, F-004 | 3 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Commissioning | 1366x768 | `from a newer KoperCAD` not on screen | shots/188004-field-import-newer-file-says-so-1366x768-02-finding-1.png |
| F-002 | S3 | Commissioning | 1366x768 | `Update KoperCAD` not on screen | shots/188004-field-import-newer-file-says-so-1366x768-03-finding-2.png |
| F-003 | S3 | Commissioning | 1920x1080 | `from a newer KoperCAD` not on screen | shots/188004-field-import-newer-file-says-so-1920x1080-02-finding-3.png |
| F-004 | S3 | Commissioning | 1920x1080 | `Update KoperCAD` not on screen | shots/188004-field-import-newer-file-says-so-1920x1080-03-finding-4.png |

### F-001 S3 `from a newer KoperCAD` not on screen

Scenario `188004-field-import-newer-file-says-so` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text Commissioning #1`
4. `wait 20`
5. `answer_dialog qa/fixtures/files/field-results-newer.kcfield`
6. `click_text "Your name"`
7. `wait 6`
8. `click 277 370`
9. `wait 20`
10. `shot newer-file`
11. `expect "from a newer KoperCAD"`

- Expected: a control or text containing `from a newer KoperCAD`
- Saw: not found in the widget tree

![F-001](shots/188004-field-import-newer-file-says-so-1366x768-02-finding-1.png)

### F-002 S3 `Update KoperCAD` not on screen

Scenario `188004-field-import-newer-file-says-so` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text Commissioning #1`
4. `wait 20`
5. `answer_dialog qa/fixtures/files/field-results-newer.kcfield`
6. `click_text "Your name"`
7. `wait 6`
8. `click 277 370`
9. `wait 20`
10. `shot newer-file`
11. `expect "from a newer KoperCAD"`
12. `expect "Update KoperCAD"`

- Expected: a control or text containing `Update KoperCAD`
- Saw: not found in the widget tree

![F-002](shots/188004-field-import-newer-file-says-so-1366x768-03-finding-2.png)

### F-003 S3 `from a newer KoperCAD` not on screen

Scenario `188004-field-import-newer-file-says-so` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text Commissioning #1`
4. `wait 20`
5. `answer_dialog qa/fixtures/files/field-results-newer.kcfield`
6. `click_text "Your name"`
7. `wait 6`
8. `click 277 370`
9. `wait 20`
10. `shot newer-file`
11. `expect "from a newer KoperCAD"`

- Expected: a control or text containing `from a newer KoperCAD`
- Saw: not found in the widget tree

![F-003](shots/188004-field-import-newer-file-says-so-1920x1080-02-finding-3.png)

### F-004 S3 `Update KoperCAD` not on screen

Scenario `188004-field-import-newer-file-says-so` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text Commissioning #1`
4. `wait 20`
5. `answer_dialog qa/fixtures/files/field-results-newer.kcfield`
6. `click_text "Your name"`
7. `wait 6`
8. `click 277 370`
9. `wait 20`
10. `shot newer-file`
11. `expect "from a newer KoperCAD"`
12. `expect "Update KoperCAD"`

- Expected: a control or text containing `Update KoperCAD`
- Saw: not found in the widget tree

![F-004](shots/188004-field-import-newer-file-says-so-1920x1080-03-finding-4.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
