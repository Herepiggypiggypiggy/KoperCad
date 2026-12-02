# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 0 passed, 2 failed; 4 finding(s) (4 blocking, S1 to S3).

Program: `/tmp/ctarget-main/debug/kopercad`, built 1796219796 (unix time), source at git 98761a7a3d.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Page properties shows why a page number with a dot is refused, as you type (21591-page-number-dot-reason-in-the-form) | Schematic | 1366x768 | fail | F-001, F-002 | 3 |
| Page properties shows why a page number with a dot is refused, as you type (1920) (21592-page-number-dot-reason-in-the-form-1920) | Schematic | 1920x1080 | fail | F-003, F-004 | 3 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Schematic | 1366x768 | `Page number:` not on screen | shots/21591-page-number-dot-reason-in-the-form-1366x768-02-finding-1.png |
| F-002 | S3 | Schematic | 1366x768 | `reserved` not on screen | shots/21591-page-number-dot-reason-in-the-form-1366x768-03-finding-2.png |
| F-003 | S3 | Schematic | 1920x1080 | `Page number:` not on screen | shots/21592-page-number-dot-reason-in-the-form-1920-1920x1080-02-finding-3.png |
| F-004 | S3 | Schematic | 1920x1080 | `reserved` not on screen | shots/21592-page-number-dot-reason-in-the-form-1920-1920x1080-03-finding-4.png |

### F-001 S3 `Page number:` not on screen

Scenario `21591-page-number-dot-reason-in-the-form` at 1366x768. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `click_text Pages`
4. `wait 20`
5. `click 150 253 right`
6. `wait 8`
7. `click_text "Properties…"`
8. `wait 10`
9. `key shift+Tab`
10. `key ctrl+a`
11. `text "1.5"`
12. `wait 8`
13. `shot dot-reason`
14. `expect "Page number:"`

- Expected: a control or text containing `Page number:`
- Saw: not found in the widget tree

![F-001](shots/21591-page-number-dot-reason-in-the-form-1366x768-02-finding-1.png)

### F-002 S3 `reserved` not on screen

Scenario `21591-page-number-dot-reason-in-the-form` at 1366x768. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `click_text Pages`
4. `wait 20`
5. `click 150 253 right`
6. `wait 8`
7. `click_text "Properties…"`
8. `wait 10`
9. `key shift+Tab`
10. `key ctrl+a`
11. `text "1.5"`
12. `wait 8`
13. `shot dot-reason`
14. `expect "Page number:"`
15. `expect "reserved"`

- Expected: a control or text containing `reserved`
- Saw: not found in the widget tree

![F-002](shots/21591-page-number-dot-reason-in-the-form-1366x768-03-finding-2.png)

### F-003 S3 `Page number:` not on screen

Scenario `21592-page-number-dot-reason-in-the-form-1920` at 1920x1080. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `click_text Pages`
4. `wait 20`
5. `click 170 190 right`
6. `wait 8`
7. `click_text "Properties…"`
8. `wait 10`
9. `key shift+Tab`
10. `key ctrl+a`
11. `text "1.5"`
12. `wait 8`
13. `shot dot-reason`
14. `expect "Page number:"`

- Expected: a control or text containing `Page number:`
- Saw: not found in the widget tree

![F-003](shots/21592-page-number-dot-reason-in-the-form-1920-1920x1080-02-finding-3.png)

### F-004 S3 `reserved` not on screen

Scenario `21592-page-number-dot-reason-in-the-form-1920` at 1920x1080. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `click_text Pages`
4. `wait 20`
5. `click 170 190 right`
6. `wait 8`
7. `click_text "Properties…"`
8. `wait 10`
9. `key shift+Tab`
10. `key ctrl+a`
11. `text "1.5"`
12. `wait 8`
13. `shot dot-reason`
14. `expect "Page number:"`
15. `expect "reserved"`

- Expected: a control or text containing `reserved`
- Saw: not found in the widget tree

![F-004](shots/21592-page-number-dot-reason-in-the-form-1920-1920x1080-03-finding-4.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
