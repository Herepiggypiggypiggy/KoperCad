# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 11 run(s): 11 passed, 0 failed; 5 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796209034 (unix time), source at git 4d334648f4.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Parts window docked at the side: the table keeps its width and the detail pane goes below it (1366x768) (20918-parts-docked-detail-below-the-table) | Parts | 1366x768 | pass | - | 2 |
| Parts window docked at the side: the table keeps its width and the detail pane goes below it (1920x1080) (20919-parts-docked-detail-below-the-table-1920) | Parts | 1920x1080 | pass | - | 2 |
| Parts window toolbar stays whole and clickable when docked at the side (20914-parts-toolbar-wraps-when-narrow) | Parts | 1366x768 | pass | F-001 | 6 |
| Parts window toolbar at 1920x1080: whole in the floating window and when docked at the side (20915-parts-toolbar-wraps-when-narrow-1920) | Parts | 1920x1080 | pass | F-002, F-003 | 7 |
| Parts window and Quality tab: the window opens under the menu bar and Quality has its question mark (186724-parts-window-opens-under-the-top-bar) | Parts | 1366x768 | pass | - | 2 |
| Parts window and Quality tab: the window opens under the menu bar and Quality has its question mark (186724-parts-window-opens-under-the-top-bar) | Parts | 1920x1080 | pass | F-004, F-005 | 4 |
| Parts window: Use for selected device is primary only with a device selected (1584-parts-window-primary-button) | Parts | 1366x768 | pass | - | 3 |
| Parts window: Use for selected device is primary only with a device selected (1584-parts-window-primary-button) | Parts | 1920x1080 | pass | - | 3 |
| Parts window: Import on a Rittal part opens the PARTcommunity hand-off with its steps (1862-rittal-parts-window) | Parts | 1366x768 | pass | - | 2 |
| Parts window: Import on a Rittal part opens the PARTcommunity hand-off with its steps (1862-rittal-parts-window) | Parts | 1920x1080 | pass | - | 2 |
| Parts: Esc clears the search first, then closes; Draw menu lists Custom device (186710-parts-esc-search-and-custom-device-menu) | Parts | 1366x768 | pass | - | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Parts | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20914-parts-toolbar-wraps-when-narrow-1366x768-06-finding-1.png |
| F-002 | S4 | Parts | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20915-parts-toolbar-wraps-when-narrow-1920-1920x1080-02-finding-2.png |
| F-003 | S4 | Parts | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20915-parts-toolbar-wraps-when-narrow-1920-1920x1080-07-finding-3.png |
| F-004 | S4 | Parts | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/186724-parts-window-opens-under-the-top-bar-1920x1080-02-finding-4.png |
| F-005 | S4 | Parts | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/186724-parts-window-opens-under-the-top-bar-1920x1080-04-finding-5.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20914-parts-toolbar-wraps-when-narrow` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `key ctrl+k`
4. `wait 4`
5. `text parts`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `expect "More"`
10. `shot parts-toolbar`
11. `check_layout`
12. `click 913 96`
13. `wait 30`
14. `expect "More"`
15. `expect "New part"`
16. `shot parts-docked-right`
17. `check_layout`
18. `click 1100 139`
19. `wait 10`
20. `text zq7`
21. `wait 10`
22. `expect "zq7"`
23. `shot search-typed`
24. `click_text "New part"`
25. `wait 20`
26. `expect "Letter codes"`
27. `shot new-part-form`
28. `click_text "More"`
29. `wait 20`
30. `expect "Import inbox"`
31. `shot more-menu`
32. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Help' over 'Import inbox'

![F-001](shots/20914-parts-toolbar-wraps-when-narrow-1366x768-06-finding-1.png)

### F-002 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20915-parts-toolbar-wraps-when-narrow-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `key ctrl+k`
4. `wait 4`
5. `text parts`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `expect "More"`
10. `shot parts-toolbar`
11. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Review'

![F-002](shots/20915-parts-toolbar-wraps-when-narrow-1920-1920x1080-02-finding-2.png)

### F-003 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20915-parts-toolbar-wraps-when-narrow-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `key ctrl+k`
4. `wait 4`
5. `text parts`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `expect "More"`
10. `shot parts-toolbar`
11. `check_layout`
12. `click 1704 80`
13. `wait 30`
14. `expect "More"`
15. `expect "New part"`
16. `shot parts-docked-right`
17. `check_layout`
18. `click 1650 139`
19. `wait 10`
20. `text zq7`
21. `wait 10`
22. `expect "zq7"`
23. `shot search-typed`
24. `click_text "New part"`
25. `wait 20`
26. `expect "Letter codes"`
27. `shot new-part-form`
28. `click_text "More"`
29. `wait 20`
30. `expect "Import inbox"`
31. `shot more-menu`
32. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Help' over 'Import inbox'

![F-003](shots/20915-parts-toolbar-wraps-when-narrow-1920-1920x1080-07-finding-3.png)

### F-004 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `186724-parts-window-opens-under-the-top-bar` at 1920x1080. Kind: layout-maybe.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key ctrl+k`
4. `text parts`
5. `wait 5`
6. `key Enter`
7. `wait 20`
8. `shot parts`
9. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Review'

![F-004](shots/186724-parts-window-opens-under-the-top-bar-1920x1080-02-finding-4.png)

### F-005 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `186724-parts-window-opens-under-the-top-bar` at 1920x1080. Kind: layout-maybe.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key ctrl+k`
4. `text parts`
5. `wait 5`
6. `key Enter`
7. `wait 20`
8. `shot parts`
9. `check_layout`
10. `click_text Quality`
11. `wait 15`
12. `shot quality`
13. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Review'

![F-005](shots/186724-parts-window-opens-under-the-top-bar-1920x1080-04-finding-5.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
