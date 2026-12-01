# KoperCAD QA run

Platform linux, window sizes 1920x1080. 2 run(s): 2 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target-shared/debug/kopercad`, built 1796100644 (unix time), source at git 65dda09471.

> **WARNING: the program is older than the newest source file by 2965 s, it was built before the latest change** The pictures may not show the current code.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| 3D vents: the proposal card with a grille already in the cabinet adds only the fan (200-3d-vents-card-with-grille) | 3D | 1366x768 | pass | F-001 | 4 |
| 3D vents: the proposal card with a grille already in the cabinet adds only the fan (200-3d-vents-card-with-grille) | 3D | 1920x1080 | pass | - | 3 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/200-3d-vents-card-with-grille-1366x768-03-finding-1.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `200-3d-vents-card-with-grille` at 1366x768. Kind: layout-maybe.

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
14. `wait_s 45`
15. `expect "Cooling selection proposes"`
16. `shot 01-before-grille`
17. `click_text "Add opening"`
18. `wait 10`
19. `click_text "Grille, high on the right wall"`
20. `wait 20`
21. `wait_s 200`
22. `expect_not "A run is going on the openings"`
23. `expect "Grille, in the right wall"`
24. `expect "Cooling selection proposes"`
25. `expect_not "too small for this flow"`
26. `expect_not "A grille of about"`
27. `shot 02-grille-then-card`
28. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-001](shots/200-3d-vents-card-with-grille-1366x768-03-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
