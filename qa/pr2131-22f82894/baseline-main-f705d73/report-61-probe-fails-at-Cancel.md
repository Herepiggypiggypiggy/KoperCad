# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 1 run(s): 0 passed, 1 failed; 1 finding(s) (1 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796135976 (unix time), source at git f705d73213.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| probe (9999-zz-probe) | 3D | 1366x768 | fail | F-001 | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | 3D | 1366x768 | step failed: click_text Cancel | shots/9999-zz-probe-1366x768-02-finding-1.png |

### F-001 S3 step failed: click_text Cancel

Scenario `9999-zz-probe` at 1366x768. Kind: step.

Steps:

1. `open qa/fixtures/cabinet-wire-heat.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `shot after-heat`
8. `click_text Cancel`

- Expected: the step runs
- Saw: no enabled widget labelled `Cancel` (match 1)

![F-001](shots/9999-zz-probe-1366x768-02-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
