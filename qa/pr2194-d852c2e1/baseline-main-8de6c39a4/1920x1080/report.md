# KoperCAD QA run

Platform linux, window sizes 1920x1080. 2 run(s): 0 passed, 2 failed; 4 finding(s) (4 blocking, S1 to S3).

Program: `/tmp/s4/app-mm`, built 1796210317 (unix time), source at git 8de6c39a46.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Save as macro with terminals selected says what to deselect (187301-save-macro-with-terminals-says-what-to-deselect) | Macros | 1366x768 | fail | F-001, F-002 | 3 |
| Save as macro with terminals selected says what to deselect (187301-save-macro-with-terminals-says-what-to-deselect) | Macros | 1920x1080 | fail | F-003, F-004 | 3 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Macros | 1366x768 | `Deselect them` not on screen | shots/187301-save-macro-with-terminals-says-what-to-deselect-1366x768-02-finding-1.png |
| F-002 | S3 | Macros | 1366x768 | `Symbol#` is on screen | shots/187301-save-macro-with-terminals-says-what-to-deselect-1366x768-03-finding-2.png |
| F-003 | S3 | Macros | 1920x1080 | `Deselect them` not on screen | shots/187301-save-macro-with-terminals-says-what-to-deselect-1920x1080-02-finding-3.png |
| F-004 | S3 | Macros | 1920x1080 | `Symbol#` is on screen | shots/187301-save-macro-with-terminals-says-what-to-deselect-1920x1080-03-finding-4.png |

### F-001 S3 `Deselect them` not on screen

Scenario `187301-save-macro-with-terminals-says-what-to-deselect` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click 400 300`
4. `key ctrl+a`
5. `wait 6`
6. `key ctrl+k`
7. `text save as macro`
8. `wait 8`
9. `key Enter`
10. `wait 20`
11. `text Whole page`
12. `key Enter`
13. `wait 12`
14. `shot refused`
15. `expect "Deselect them"`

- Expected: a control or text containing `Deselect them`
- Saw: not found in the widget tree

![F-001](shots/187301-save-macro-with-terminals-says-what-to-deselect-1366x768-02-finding-1.png)

### F-002 S3 `Symbol#` is on screen

Scenario `187301-save-macro-with-terminals-says-what-to-deselect` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click 400 300`
4. `key ctrl+a`
5. `wait 6`
6. `key ctrl+k`
7. `text save as macro`
8. `wait 8`
9. `key Enter`
10. `wait 20`
11. `text Whole page`
12. `key Enter`
13. `wait 12`
14. `shot refused`
15. `expect "Deselect them"`
16. `expect_not "Symbol#"`

- Expected: nothing containing `Symbol#`
- Saw: found in the widget tree

![F-002](shots/187301-save-macro-with-terminals-says-what-to-deselect-1366x768-03-finding-2.png)

### F-003 S3 `Deselect them` not on screen

Scenario `187301-save-macro-with-terminals-says-what-to-deselect` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click 400 300`
4. `key ctrl+a`
5. `wait 6`
6. `key ctrl+k`
7. `text save as macro`
8. `wait 8`
9. `key Enter`
10. `wait 20`
11. `text Whole page`
12. `key Enter`
13. `wait 12`
14. `shot refused`
15. `expect "Deselect them"`

- Expected: a control or text containing `Deselect them`
- Saw: not found in the widget tree

![F-003](shots/187301-save-macro-with-terminals-says-what-to-deselect-1920x1080-02-finding-3.png)

### F-004 S3 `Symbol#` is on screen

Scenario `187301-save-macro-with-terminals-says-what-to-deselect` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click 400 300`
4. `key ctrl+a`
5. `wait 6`
6. `key ctrl+k`
7. `text save as macro`
8. `wait 8`
9. `key Enter`
10. `wait 20`
11. `text Whole page`
12. `key Enter`
13. `wait 12`
14. `shot refused`
15. `expect "Deselect them"`
16. `expect_not "Symbol#"`

- Expected: nothing containing `Symbol#`
- Saw: found in the widget tree

![F-004](shots/187301-save-macro-with-terminals-says-what-to-deselect-1920x1080-03-finding-4.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
