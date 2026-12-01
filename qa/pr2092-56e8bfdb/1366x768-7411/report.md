# KoperCAD QA run

Platform linux, window sizes 1366x768. 1 run(s): 1 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/ct/debug/kopercad`, built 1796127195 (unix time), source at git 56e8bfdb01.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| First run: Open example on the start screen opens Templates and examples, the motor starter is a tile (7411-first-run-open-example) | Start | 1366x768 | pass | F-001 | 5 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Start | 1366x768 | 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7411-first-run-open-example-1366x768-03-finding-1.png |

### F-001 S4 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7411-first-run-open-example` at 1366x768. Kind: layout-maybe.

Steps:

1. `shot first-run-start`
2. `expect "Try the fast keys"`
3. `expect "Open example"`
4. `click_text "Open example"`
5. `wait 20`
6. `shot first-run-templates-and-examples`
7. `expect "Open motor starter example"`
8. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Open motor starter example'; 'Open example' over 'Open motor centre example'; 'Try the fast keys' over 'Open roller door example'; 'Cabinet' over 'Open crane cabinet example'; 'Cabinet' over 'Open PLC cabinet example'

![F-001](shots/7411-first-run-open-example-1366x768-03-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
