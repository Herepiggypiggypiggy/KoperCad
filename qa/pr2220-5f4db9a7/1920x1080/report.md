# KoperCAD QA run

Platform linux, window sizes 1920x1080. 2 run(s): 2 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/s4/app-k2`, built 1796219142 (unix time), source at git 5f4db9a787.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Custom device creator can add the device to the parts catalog (187901-custom-device-creator-parts-catalog) | Parts | 1366x768 | pass | F-001 | 2 |
| Custom device creator can add the device to the parts catalog (187901-custom-device-creator-parts-catalog) | Parts | 1920x1080 | pass | - | 1 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Parts | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/187901-custom-device-creator-parts-catalog-1366x768-02-finding-1.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `187901-custom-device-creator-parts-catalog` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text custom device`
5. `wait 8`
6. `key Enter`
7. `wait 15`
8. `expect "Parts catalog"`
9. `click_text "Parts catalog"`
10. `wait 8`
11. `shot creator-catalog`
12. `expect "Order number"`
13. `expect "Maker"`
14. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Reports' over 'Close window'

![F-001](shots/187901-custom-device-creator-parts-catalog-1366x768-02-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
