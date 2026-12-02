# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 4 passed, 0 failed; 3 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796223542 (unix time), source at git 2ec94ebf39.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Parts window docked at the side: the table keeps its width and the detail pane goes below it (1366x768) (20918-parts-docked-detail-below-the-table) | Parts | 1366x768 | pass | - | 2 |
| Parts window docked at the side: the table keeps its width and the detail pane goes below it (1920x1080) (20919-parts-docked-detail-below-the-table-1920) | Parts | 1920x1080 | pass | - | 2 |
| Parts window toolbar stays whole and clickable when docked at the side (20914-parts-toolbar-wraps-when-narrow) | Parts | 1366x768 | pass | F-001 | 6 |
| Parts window toolbar at 1920x1080: whole in the floating window and when docked at the side (20915-parts-toolbar-wraps-when-narrow-1920) | Parts | 1920x1080 | pass | F-002, F-003 | 7 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Parts | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20914-parts-toolbar-wraps-when-narrow-1366x768-06-finding-1.png |
| F-002 | S4 | Parts | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20915-parts-toolbar-wraps-when-narrow-1920-1920x1080-02-finding-2.png |
| F-003 | S4 | Parts | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20915-parts-toolbar-wraps-when-narrow-1920-1920x1080-07-finding-3.png |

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

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
