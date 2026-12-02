# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 3 run(s): 3 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796184153 (unix time), source at git c760ea1105.

App: 1280.0x688.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| 3D Heat: the status line sits on its own row, and the Cooling advice window shows its notes once (112-3d-heat-panel-row-and-advice) | 3D | 1280x688 | pass | F-001 | 4 |
| 3D Heat: the status line sits on its own row, and the Cooling advice window shows its notes once (112-3d-heat-panel-row-and-advice) | 3D | 1366x768 | pass | - | 3 |
| 3D Heat: the status line sits on its own row, and the Cooling advice window shows its notes once (112-3d-heat-panel-row-and-advice) | 3D | 1920x1080 | pass | - | 3 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | 3D | 1280x688 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/112-3d-heat-panel-row-and-advice-1280x688-02-finding-1.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `112-3d-heat-panel-row-and-advice` at 1280x688. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait 10`
9. `click_text Auto #1`
10. `wait 10`
11. `wait 30`
12. `try click_text Cancel`
13. `wait 30`
14. `try click_text Cancel`
15. `wait 20`
16. `click_text "Settings for the next run"`
17. `wait 10`
18. `click_text Quick`
19. `wait 10`
20. `click_text Simulate #2`
21. `wait_s 45`
22. `shot heat-panel-after-run`
23. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Off' over ''


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
