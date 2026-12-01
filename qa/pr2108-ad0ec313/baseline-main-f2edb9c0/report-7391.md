# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 3 run(s): 1 passed, 2 failed; 2 finding(s) (2 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796132174 (unix time), source at git f2edb9c04f.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Help popups open: the ? in Standards check opens its text and it fits the window (7391-help-popups-open) | Windows | 1366x768 | fail | F-001 | 2 |
| Menus stay open while the heat run goes (7391-menus-while-heat-runs) | Menus | 1366x768 | pass | - | 3 |
| Help popups open: the ? in Standards check opens its text and it fits the window (7391b-help-popups-open-1920) | Windows | 1920x1080 | fail | F-002 | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Windows | 1366x768 | `Each standard you tick adds its findings` not on screen | shots/7391-help-popups-open-1366x768-02-finding-1.png |
| F-002 | S3 | Windows | 1920x1080 | `Each standard you tick adds its findings` not on screen | shots/7391b-help-popups-open-1920-1920x1080-02-finding-2.png |

### F-001 S3 `Each standard you tick adds its findings` not on screen

Scenario `7391-help-popups-open` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text Standards check`
5. `key enter`
6. `wait 10`
7. `click 1180 149`
8. `wait 5`
9. `shot standards-popup-open`
10. `expect "Each standard you tick adds its findings"`

- Expected: a control or text containing `Each standard you tick adds its findings`
- Saw: not found in the widget tree

![F-001](shots/7391-help-popups-open-1366x768-02-finding-1.png)

### F-002 S3 `Each standard you tick adds its findings` not on screen

Scenario `7391b-help-popups-open-1920` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text Standards check`
5. `key enter`
6. `wait 10`
7. `click 1734 149`
8. `wait 5`
9. `shot standards-popup-open`
10. `expect "Each standard you tick adds its findings"`

- Expected: a control or text containing `Each standard you tick adds its findings`
- Saw: not found in the widget tree

![F-002](shots/7391b-help-popups-open-1920-1920x1080-02-finding-2.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
