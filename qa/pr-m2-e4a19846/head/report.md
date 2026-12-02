# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 2 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796223103 (unix time), source at git e4a19846e3.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Add CAD files: a file named 3RT2016-1AP01X is not Checked against 3RT2016-1AP01 (188003-cad-file-with-extra-characters-is-not-checked) | Parts | 1366x768 | pass | F-001 | 2 |
| Add CAD files: a file named 3RT2016-1AP01X is not Checked against 3RT2016-1AP01 (188003-cad-file-with-extra-characters-is-not-checked) | Parts | 1920x1080 | pass | F-002 | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Parts | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/188003-cad-file-with-extra-characters-is-not-checked-1366x768-02-finding-1.png |
| F-002 | S4 | Parts | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/188003-cad-file-with-extra-characters-is-not-checked-1920x1080-02-finding-2.png |

### F-001 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-001](shots/188003-cad-file-with-extra-characters-is-not-checked-1366x768-02-finding-1.png)

### F-002 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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
- Saw: 'New project' over 'Help'

![F-002](shots/188003-cad-file-with-extra-characters-is-not-checked-1920x1080-02-finding-2.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
