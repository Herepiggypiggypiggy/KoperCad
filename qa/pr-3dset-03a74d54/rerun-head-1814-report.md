# KoperCAD QA run

Platform linux, window sizes 1920x1080. 2 run(s): 2 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target-shared/debug/kopercad`, built 1796100644 (unix time), source at git 65dda09471.

> **WARNING: the program is older than the newest source file by 2965 s, it was built before the latest change** The pictures may not show the current code.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| 3D Heat vents: air in and air out balance (solver fluxes) with a fan and a grille (1814-3d-vents-air-in-equals-air-out) | 3D | 1366x768 | pass | F-001 | 4 |
| 3D Heat vents: air in and air out balance (solver fluxes) with a fan and a grille (1814-3d-vents-air-in-equals-air-out) | 3D | 1920x1080 | pass | - | 3 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1814-3d-vents-air-in-equals-air-out-1366x768-03-finding-1.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1814-3d-vents-air-in-equals-air-out` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait 10`
9. `click_text "Settings for the next run"`
10. `wait 10`
11. `click_text Quick`
12. `wait 10`
13. `click_text Simulate #2`
14. `wait_s 200`
15. `expect_not "Preliminary"`
16. `move 700 650`
17. `wait 10`
18. `click_text "Cooling selection"`
19. `wait 10`
20. `click_text "Add the filter fan and a grille to the cabinet"`
21. `wait 20`
22. `shot 01-before-the-run-with-openings`
23. `wait_s 300`
24. `expect_not "Preliminary"`
25. `expect "Through-flow"`
26. `expect "air in"`
27. `expect "m³/h (model)"`
28. `expect_not "Model estimate, not a measurement"`
29. `shot 02-vents-and-fans-balance`
30. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-001](shots/1814-3d-vents-air-in-equals-air-out-1366x768-03-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
