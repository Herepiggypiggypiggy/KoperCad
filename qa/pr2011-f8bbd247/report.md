# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/kc-target/debug/kopercad`, built 1796051446 (unix time), source at git f8bbd247c1.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Make a custom device from an empty search (busbar), place it (9820-custom-device) | Schematic | 1366x768 | pass | F-001 | 5 |
| Make a custom device from an empty search (busbar), place it (9820-custom-device) | Schematic | 1920x1080 | pass | - | 4 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Schematic | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9820-custom-device-1366x768-03-finding-1.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9820-custom-device` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key q`
4. `wait 6`
5. `text "busbar zzq"`
6. `wait 10`
7. `shot search-no-match`
8. `expect "No match"`
9. `expect "as a custom device"`
10. `click_text "as a custom device"`
11. `wait 12`
12. `shot creator`
13. `expect "Connection points"`
14. `expect "busbar zzq"`
15. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Reports' over 'Close window'

![F-001](shots/9820-custom-device-1366x768-03-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
