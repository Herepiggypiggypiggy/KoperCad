# KoperCAD QA run

Platform linux, window sizes 1366x768. 1 run(s): 1 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/kopercad/target/debug/kopercad`, built 1796091718 (unix time), source at git 9aff4e1b45.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| 3D: the Wire runs list says how many wires are drawn and how long they are (7698-tmp-baseline) | 3D | 1366x768 | pass | F-001 | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7698-tmp-baseline-1366x768-02-finding-1.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7698-tmp-baseline` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text 3D`
4. `wait 40`
5. `key ctrl+k`
6. `wait 3`
7. `text wire runs`
8. `wait 4`
9. `key Enter`
10. `wait 40`
11. `shot count-line`
12. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '12   750 mm' over 'Not drawn (22)'

![F-001](shots/7698-tmp-baseline-1366x768-02-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
