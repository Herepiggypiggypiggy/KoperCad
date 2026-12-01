# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 1 run(s): 0 passed, 1 failed; 2 finding(s) (2 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796132059 (unix time), source at git f2edb9c04f.

App: 1920.0x1080.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Pin names: company templates typed in Project > Rules change what Check > Issues calls usual (1920x1080) (2413-pin-names-company-templates-1920) | Schematic | 1920x1080 | fail | F-001, F-002 | 4 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Schematic | 1920x1080 | `1 class read` not on screen | shots/2413-pin-names-company-templates-1920-1920x1080-03-finding-1.png |
| F-002 | S3 | Schematic | 1920x1080 | step failed: click_text "Save pin names" | shots/2413-pin-names-company-templates-1920-1920x1080-04-finding-2.png |

### F-001 S3 `1 class read` not on screen

Scenario `2413-pin-names-company-templates-1920` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/pin-names.kopercad`
2. `wait 30`
3. `key ctrl+k`
4. `wait 10`
5. `text rules`
6. `wait 10`
7. `key Return`
8. `wait 20`
9. `expect "Usual pin names"`
10. `scroll 1740 500 -600`
11. `wait 10`
12. `shot scrolled`
13. `click 1740 882`
14. `key ctrl+a`
15. `wait 5`
16. `text class = [{ id = 'motor.brake', label = 'brake motor', functions = ['motor.ac3'], set = [{ name = 'with brake', required = ['U1', 'V1', 'W1', 'BD1', 'BD2'] }] }]`
17. `wait 10`
18. `shot typed-and-read`
19. `expect "1 class read"`

- Expected: a control or text containing `1 class read`
- Saw: not found in the widget tree

![F-001](shots/2413-pin-names-company-templates-1920-1920x1080-03-finding-1.png)

### F-002 S3 step failed: click_text "Save pin names"

Scenario `2413-pin-names-company-templates-1920` at 1920x1080. Kind: step.

Steps:

1. `open qa/fixtures/pin-names.kopercad`
2. `wait 30`
3. `key ctrl+k`
4. `wait 10`
5. `text rules`
6. `wait 10`
7. `key Return`
8. `wait 20`
9. `expect "Usual pin names"`
10. `scroll 1740 500 -600`
11. `wait 10`
12. `shot scrolled`
13. `click 1740 882`
14. `key ctrl+a`
15. `wait 5`
16. `text class = [{ id = 'motor.brake', label = 'brake motor', functions = ['motor.ac3'], set = [{ name = 'with brake', required = ['U1', 'V1', 'W1', 'BD1', 'BD2'] }] }]`
17. `wait 10`
18. `shot typed-and-read`
19. `expect "1 class read"`
20. `click_text "Save pin names"`

- Expected: the step runs
- Saw: no enabled widget labelled `Save pin names` (match 1)

![F-002](shots/2413-pin-names-company-templates-1920-1920x1080-04-finding-2.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
