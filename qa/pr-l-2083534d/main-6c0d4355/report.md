# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 0 passed, 2 failed; 2 finding(s) (2 blocking, S1 to S3).

Program: `/tmp/kc-target-main/debug/kopercad`, built 1796222897 (unix time), source at git 6c0d435528.

> **WARNING: the program is older than the HEAD commit by 505 s, rebuild before testing** The pictures may not show the current code.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Languages window: a language file saved with a byte order mark loads (188005-language-file-with-bom-loads) | Reports | 1366x768 | fail | F-001 | 2 |
| Languages window: a language file saved with a byte order mark loads (188005-language-file-with-bom-loads) | Reports | 1920x1080 | fail | F-002 | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Reports | 1366x768 | `Loaded 1 texts for de` not on screen | shots/188005-language-file-with-bom-loads-1366x768-02-finding-1.png |
| F-002 | S3 | Reports | 1920x1080 | `Loaded 1 texts for de` not on screen | shots/188005-language-file-with-bom-loads-1920x1080-02-finding-2.png |

### F-001 S3 `Loaded 1 texts for de` not on screen

Scenario `188005-language-file-with-bom-loads` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text languages`
6. `wait 6`
7. `key Enter`
8. `wait 8`
9. `answer_dialog qa/fixtures/files/language-with-bom.kopercad-lang.json`
10. `click_text "Load language file..."`
11. `wait 10`
12. `shot loaded`
13. `expect "Loaded 1 texts for de"`

- Expected: a control or text containing `Loaded 1 texts for de`
- Saw: not found in the widget tree

![F-001](shots/188005-language-file-with-bom-loads-1366x768-02-finding-1.png)

### F-002 S3 `Loaded 1 texts for de` not on screen

Scenario `188005-language-file-with-bom-loads` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text languages`
6. `wait 6`
7. `key Enter`
8. `wait 8`
9. `answer_dialog qa/fixtures/files/language-with-bom.kopercad-lang.json`
10. `click_text "Load language file..."`
11. `wait 10`
12. `shot loaded`
13. `expect "Loaded 1 texts for de"`

- Expected: a control or text containing `Loaded 1 texts for de`
- Saw: not found in the widget tree

![F-002](shots/188005-language-file-with-bom-loads-1920x1080-02-finding-2.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
