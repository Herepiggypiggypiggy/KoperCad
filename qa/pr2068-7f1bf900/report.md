# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 3 run(s): 3 passed, 0 failed; 7 finding(s) (0 blocking, S1 to S3).



App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Left rail on every workspace keeps its foot reachable (20900-rail-short-window) | Workspaces | 1366x768 | pass | - | 8 |
| Left rail on every workspace keeps its foot reachable (20900-rail-short-window) | Workspaces | 1920x1080 | pass | - | 8 |
| Left rail at 900x600 keeps its foot reachable (20901-rail-short-window-900) | Workspaces | 900x600 | pass | F-001, F-002, F-003, F-004, F-005, F-006, F-007 | 16 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Workspaces | 900x600 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20901-rail-short-window-900-900x600-02-finding-1.png |
| F-002 | S4 | Workspaces | 900x600 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20901-rail-short-window-900-900x600-04-finding-2.png |
| F-003 | S4 | Workspaces | 900x600 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20901-rail-short-window-900-900x600-06-finding-3.png |
| F-004 | S4 | Workspaces | 900x600 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20901-rail-short-window-900-900x600-08-finding-4.png |
| F-005 | S4 | Workspaces | 900x600 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20901-rail-short-window-900-900x600-11-finding-5.png |
| F-006 | S4 | Workspaces | 900x600 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20901-rail-short-window-900-900x600-13-finding-6.png |
| F-007 | S4 | Workspaces | 900x600 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20901-rail-short-window-900-900x600-15-finding-7.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20901-rail-short-window-900` at 900x600. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `shot schematic`
4. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cables' over 'Expand'

![F-001](shots/20901-rail-short-window-900-900x600-02-finding-1.png)

### F-002 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20901-rail-short-window-900` at 900x600. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `shot schematic`
4. `check_layout`
5. `click 201 28`
6. `wait 30`
7. `shot cabinet`
8. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cabinet as table' over 'Expand'

![F-002](shots/20901-rail-short-window-900-900x600-04-finding-2.png)

### F-003 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20901-rail-short-window-900` at 900x600. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `shot schematic`
4. `check_layout`
5. `click 201 28`
6. `wait 30`
7. `shot cabinet`
8. `check_layout`
9. `click 131 28`
10. `wait 20`
11. `click 243 28`
12. `wait 30`
13. `shot 3d`
14. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '3D hints' over 'Expand'

![F-003](shots/20901-rail-short-window-900-900x600-06-finding-3.png)

### F-004 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20901-rail-short-window-900` at 900x600. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `shot schematic`
4. `check_layout`
5. `click 201 28`
6. `wait 30`
7. `shot cabinet`
8. `check_layout`
9. `click 131 28`
10. `wait 20`
11. `click 243 28`
12. `wait 30`
13. `shot 3d`
14. `check_layout`
15. `click 131 28`
16. `wait 20`
17. `click 285 28`
18. `wait 30`
19. `shot reports`
20. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Help' over 'Plain layout'

![F-004](shots/20901-rail-short-window-900-900x600-08-finding-4.png)

### F-005 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20901-rail-short-window-900` at 900x600. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `shot schematic`
4. `check_layout`
5. `click 201 28`
6. `wait 30`
7. `shot cabinet`
8. `check_layout`
9. `click 131 28`
10. `wait 20`
11. `click 243 28`
12. `wait 30`
13. `shot 3d`
14. `check_layout`
15. `click 131 28`
16. `wait 20`
17. `click 285 28`
18. `wait 30`
19. `shot reports`
20. `check_layout`
21. `click 131 28`
22. `wait 20`
23. `click 327 28`
24. `wait 30`
25. `shot commissioning`
26. `check_layout`
27. `click 131 28`
28. `wait 20`
29. `click_text Expand`
30. `wait 10`
31. `shot schematic-expanded`
32. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cables' over 'Collapse'

![F-005](shots/20901-rail-short-window-900-900x600-11-finding-5.png)

### F-006 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20901-rail-short-window-900` at 900x600. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `shot schematic`
4. `check_layout`
5. `click 201 28`
6. `wait 30`
7. `shot cabinet`
8. `check_layout`
9. `click 131 28`
10. `wait 20`
11. `click 243 28`
12. `wait 30`
13. `shot 3d`
14. `check_layout`
15. `click 131 28`
16. `wait 20`
17. `click 285 28`
18. `wait 30`
19. `shot reports`
20. `check_layout`
21. `click 131 28`
22. `wait 20`
23. `click 327 28`
24. `wait 30`
25. `shot commissioning`
26. `check_layout`
27. `click 131 28`
28. `wait 20`
29. `click_text Expand`
30. `wait 10`
31. `shot schematic-expanded`
32. `check_layout`
33. `click_text Cabinet #1`
34. `wait 30`
35. `shot cabinet-expanded`
36. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cabinet as table' over 'Collapse'

![F-006](shots/20901-rail-short-window-900-900x600-13-finding-6.png)

### F-007 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20901-rail-short-window-900` at 900x600. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `shot schematic`
4. `check_layout`
5. `click 201 28`
6. `wait 30`
7. `shot cabinet`
8. `check_layout`
9. `click 131 28`
10. `wait 20`
11. `click 243 28`
12. `wait 30`
13. `shot 3d`
14. `check_layout`
15. `click 131 28`
16. `wait 20`
17. `click 285 28`
18. `wait 30`
19. `shot reports`
20. `check_layout`
21. `click 131 28`
22. `wait 20`
23. `click 327 28`
24. `wait 30`
25. `shot commissioning`
26. `check_layout`
27. `click 131 28`
28. `wait 20`
29. `click_text Expand`
30. `wait 10`
31. `shot schematic-expanded`
32. `check_layout`
33. `click_text Cabinet #1`
34. `wait 30`
35. `shot cabinet-expanded`
36. `check_layout`
37. `click_text 3D`
38. `wait 30`
39. `shot 3d-expanded`
40. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '3D hints' over 'Collapse'

![F-007](shots/20901-rail-short-window-900-900x600-15-finding-7.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
