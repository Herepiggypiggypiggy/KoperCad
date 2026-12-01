# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 50 run(s): 48 passed, 2 failed; 15 finding(s) (2 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796132025 (unix time), source at git 6c02ec3341.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Every top menu opens and fits (03-menus) | Menus | 1366x768 | pass | - | 8 |
| Every top menu opens and fits (03-menus) | Menus | 1920x1080 | pass | F-001, F-002, F-003 | 11 |
| Command search (Ctrl+K) (04-command-search) | Search | 1366x768 | pass | - | 2 |
| Command search (Ctrl+K) (04-command-search) | Search | 1920x1080 | pass | - | 2 |
| Keyboard focus ring on a segment and a long submenu that scrolls (1903-focus-and-submenu) | Layout | 1366x768 | pass | - | 6 |
| Keyboard focus ring on a segment and a long submenu that scrolls (1903-focus-and-submenu) | Layout | 1920x1080 | pass | - | 6 |
| App menu: two panes, search and keys, dark and light (721-app-menu) | Layout | 1366x768 | pass | F-004, F-005, F-006 | 10 |
| App menu: two panes, search and keys, dark and light (721-app-menu) | Layout | 1920x1080 | pass | F-007, F-008, F-009 | 10 |
| App menu: grey rows say why, and a name match leads the search (723-app-menu-reasons) | Layout | 1366x768 | pass | F-010, F-011 | 4 |
| App menu: grey rows say why, and a name match leads the search (723-app-menu-reasons) | Layout | 1920x1080 | pass | F-012, F-013 | 4 |
| Menu trim: rows that moved to a rail are gone from View, the rail still has them (725-menu-trim) | Layout | 1366x768 | pass | - | 4 |
| Menu trim: rows that moved to a rail are gone from View, the rail still has them (725-menu-trim) | Layout | 1920x1080 | pass | - | 4 |
| Escape closes a menu and leaves Live running (7395-escape-closes-menu-not-live) | Menus | 1366x768 | pass | - | 1 |
| Escape closes a menu and leaves Live running (7395-escape-closes-menu-not-live) | Menus | 1920x1080 | pass | - | 1 |
| View > 3D and its sibling submenus open inside the window and every row is reachable (7604-3d-view-submenu-1366x768) | 3D | 1366x768 | pass | - | 5 |
| View > 3D and its sibling submenus open inside the window and every row is reachable (7604-3d-view-submenu-1366x768) | 3D | 1920x1080 | pass | - | 5 |
| User manual: Help menu, F1 and the screenshots the manual uses (80-manual-help) | Help | 1366x768 | pass | - | 7 |
| User manual: Help menu, F1 and the screenshots the manual uses (80-manual-help) | Help | 1920x1080 | pass | - | 7 |
| A manual that cannot be opened is a job flag with a popover (9529c-job-flag-manual-not-opened) | Files | 1366x768 | pass | - | 1 |
| A manual that cannot be opened is a job flag with a popover (9529c-job-flag-manual-not-opened) | Files | 1920x1080 | pass | - | 1 |
| Ctrl+K: a greyed command says why when Enter is pressed (9860-command-search-greyed-says-why) | Search | 1366x768 | fail | F-014 | 3 |
| Ctrl+K: a greyed command says why when Enter is pressed (9860-command-search-greyed-says-why) | Search | 1920x1080 | fail | F-015 | 3 |
| Ctrl+K finds the grid, cabinet words and a typed circuit with values (9861-command-search-catalog-words) | Search | 1366x768 | pass | - | 3 |
| Ctrl+K finds the grid, cabinet words and a typed circuit with values (9861-command-search-catalog-words) | Search | 1920x1080 | pass | - | 3 |
| No project open: the status bar shows no grid or zoom (9883-no-project-status-bar-has-no-grid) | Search | 1366x768 | pass | - | 1 |
| No project open: the status bar shows no grid or zoom (9883-no-project-status-bar-has-no-grid) | Search | 1920x1080 | pass | - | 1 |
| Simulation status is a status bar slot in Cabinet and 3D, no floating chip (18110-status-bar-heat-chip) | Heat | 1366x768 | pass | - | 7 |
| Simulation status is a status bar slot in Cabinet and 3D, no floating chip (18110-status-bar-heat-chip) | Heat | 1920x1080 | pass | - | 7 |
| Defect warning and Fast keys progress are status bar chips under Live (18111-status-bar-defect-and-fast-keys) | Live | 1366x768 | pass | - | 3 |
| Defect warning and Fast keys progress are status bar chips under Live (18111-status-bar-defect-and-fast-keys) | Live | 1920x1080 | pass | - | 3 |
| Fast keys card is a pane of the right strip, Live off (18133-fast-keys-pane-without-live) | Learn | 1366x768 | pass | - | 1 |
| Fast keys card is a pane of the right strip, Live off (18133-fast-keys-pane-without-live) | Learn | 1920x1080 | pass | - | 1 |
| Edit menu: Undo names the step it takes back (186714-edit-menu-names-the-step) | Schematic | 1366x768 | pass | - | 1 |
| Edit menu: Undo names the step it takes back (186714-edit-menu-names-the-step) | Schematic | 1920x1080 | pass | - | 1 |
| A toast stands above the tool dock, never over it (55-toast-clear-of-dock) | Layout | 1366x768 | pass | - | 1 |
| A toast stands above the tool dock, never over it (55-toast-clear-of-dock) | Layout | 1920x1080 | pass | - | 1 |
| A toast fades in quietly and is fully readable once settled (330-quiet-toast-fade) | Layout | 1366x768 | pass | - | 2 |
| A toast fades in quietly and is fully readable once settled (330-quiet-toast-fade) | Layout | 1920x1080 | pass | - | 2 |
| Hostile: every kind of key while a tool is half-finished (601-hostile-keys-in-odd-states) | Hostile | 1366x768 | pass | - | 6 |
| Hostile: every kind of key while a tool is half-finished (601-hostile-keys-in-odd-states) | Hostile | 1920x1080 | pass | - | 6 |
| Ctrl+K live view leads to the Live view; a lesson says where the replaced project went (54-palette-live-view) | Palette | 1366x768 | pass | - | 2 |
| Ctrl+K live view leads to the Live view; a lesson says where the replaced project went (54-palette-live-view) | Palette | 1920x1080 | pass | - | 2 |
| Recovering a damaged project can be found (37-recover-discoverable) | Start | 1366x768 | pass | - | 5 |
| Recovering a damaged project can be found (37-recover-discoverable) | Start | 1920x1080 | pass | - | 5 |
| Live message is whole or cut with a ?; Show in... greyed without a device and live with one; View > 3D list; Ctrl+K rails; shortcut sheet fits (20910-shell-status-cut-and-show-in-grey) | Shell | 1366x768 | pass | - | 7 |
| Live message is whole or cut with a ?; Show in... greyed without a device and live with one; View > 3D list; Ctrl+K rails; shortcut sheet fits (20910-shell-status-cut-and-show-in-grey) | Shell | 1920x1080 | pass | - | 7 |
| Skipped keymap.txt lines keep their warning triangle after a project opens (20911-keymap-skipped-lines-warning) | Shell | 1366x768 | pass | - | 2 |
| Skipped keymap.txt lines keep their warning triangle after a project opens (20911-keymap-skipped-lines-warning) | Shell | 1920x1080 | pass | - | 2 |
| F1 on another workspace replaces the Manual written toast instead of stacking a second one (20912-manual-f1-one-toast) | Shell | 1366x768 | pass | - | 2 |
| F1 on another workspace replaces the Manual written toast instead of stacking a second one (20912-manual-f1-one-toast) | Shell | 1920x1080 | pass | - | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Menus | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/03-menus-1920x1080-02-finding-1.png |
| F-002 | S4 | Menus | 1920x1080 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/03-menus-1920x1080-05-finding-2.png |
| F-003 | S4 | Menus | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/03-menus-1920x1080-08-finding-3.png |
| F-004 | S4 | Layout | 1366x768 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/721-app-menu-1366x768-03-finding-4.png |
| F-005 | S4 | Layout | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/721-app-menu-1366x768-07-finding-5.png |
| F-006 | S4 | Layout | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/721-app-menu-1366x768-10-finding-6.png |
| F-007 | S4 | Layout | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/721-app-menu-1920x1080-03-finding-7.png |
| F-008 | S4 | Layout | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/721-app-menu-1920x1080-07-finding-8.png |
| F-009 | S4 | Layout | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/721-app-menu-1920x1080-10-finding-9.png |
| F-010 | S4 | Layout | 1366x768 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/723-app-menu-reasons-1366x768-02-finding-10.png |
| F-011 | S4 | Layout | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/723-app-menu-reasons-1366x768-04-finding-11.png |
| F-012 | S4 | Layout | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/723-app-menu-reasons-1920x1080-02-finding-12.png |
| F-013 | S4 | Layout | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/723-app-menu-reasons-1920x1080-04-finding-13.png |
| F-014 | S3 | Search | 1366x768 | `No project is open` not on screen | shots/9860-command-search-greyed-says-why-1366x768-02-finding-14.png |
| F-015 | S3 | Search | 1920x1080 | `No project is open` not on screen | shots/9860-command-search-greyed-says-why-1920x1080-02-finding-15.png |

### F-001 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `03-menus` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text File #1`
4. `wait 6`
5. `shot menu-file`
6. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Open ⏵'; '' over 'Open ⏵'; '' over 'Open ⏵'

![F-001](shots/03-menus-1920x1080-02-finding-1.png)

### F-002 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `03-menus` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text File #1`
4. `wait 6`
5. `shot menu-file`
6. `check_layout`
7. `key Escape`
8. `click_text Edit #1`
9. `wait 6`
10. `shot menu-edit`
11. `check_layout`
12. `key Escape`
13. `click_text Draw #1`
14. `wait 6`
15. `shot menu-draw`
16. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Connect W'; '' over 'Connect W'; '' over 'Connect W'; 'Cabinets' over 'Wiring mode Shift+W'; '' over 'Cable C'

![F-002](shots/03-menus-1920x1080-05-finding-2.png)

### F-003 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `03-menus` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text File #1`
4. `wait 6`
5. `shot menu-file`
6. `check_layout`
7. `key Escape`
8. `click_text Edit #1`
9. `wait 6`
10. `shot menu-edit`
11. `check_layout`
12. `key Escape`
13. `click_text Draw #1`
14. `wait 6`
15. `shot menu-draw`
16. `check_layout`
17. `key Escape`
18. `click_text View #1`
19. `wait 6`
20. `shot menu-view`
21. `check_layout`
22. `key Escape`
23. `click_text Check #1`
24. `wait 6`
25. `shot menu-check`
26. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Calculations'

![F-003](shots/03-menus-1920x1080-08-finding-3.png)

### F-004 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `721-app-menu` at 1366x768. Kind: layout-maybe.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Hidden`
10. `wait 6`
11. `key Escape`
12. `wait 8`
13. `shot bar-without-menu-names`
14. `key F10`
15. `wait 10`
16. `expect "About"`
17. `expect "Preferences"`
18. `shot file-dark`
19. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Simulate'; 'New project' over 'Help'; 'Open example' over 'Import'

![F-004](shots/721-app-menu-1366x768-03-finding-4.png)

### F-005 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `721-app-menu` at 1366x768. Kind: layout-maybe.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Hidden`
10. `wait 6`
11. `key Escape`
12. `wait 8`
13. `shot bar-without-menu-names`
14. `key F10`
15. `wait 10`
16. `expect "About"`
17. `expect "Preferences"`
18. `shot file-dark`
19. `check_layout`
20. `key alt+v`
21. `wait 6`
22. `expect "Reset panel layout"`
23. `shot view-dark`
24. `key alt+h`
25. `wait 6`
26. `shot help-dark`
27. `text pdf`
28. `wait 8`
29. `shot search-dark`
30. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Simulate'; 'New project' over 'Help'

![F-005](shots/721-app-menu-1366x768-07-finding-5.png)

### F-006 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `721-app-menu` at 1366x768. Kind: layout-maybe.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Hidden`
10. `wait 6`
11. `key Escape`
12. `wait 8`
13. `shot bar-without-menu-names`
14. `key F10`
15. `wait 10`
16. `expect "About"`
17. `expect "Preferences"`
18. `shot file-dark`
19. `check_layout`
20. `key alt+v`
21. `wait 6`
22. `expect "Reset panel layout"`
23. `shot view-dark`
24. `key alt+h`
25. `wait 6`
26. `shot help-dark`
27. `text pdf`
28. `wait 8`
29. `shot search-dark`
30. `check_layout`
31. `key Escape`
32. `wait 6`
33. `key ctrl+k`
34. `wait 6`
35. `text preferences`
36. `wait 8`
37. `key Enter`
38. `wait 10`
39. `click_text Light`
40. `wait 10`
41. `key Escape`
42. `wait 6`
43. `key F10`
44. `wait 10`
45. `shot file-light`
46. `key alt+v`
47. `wait 6`
48. `shot view-light`
49. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Simulate'; 'New project' over 'Help'

![F-006](shots/721-app-menu-1366x768-10-finding-6.png)

### F-007 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `721-app-menu` at 1920x1080. Kind: layout-maybe.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Hidden`
10. `wait 6`
11. `key Escape`
12. `wait 8`
13. `shot bar-without-menu-names`
14. `key F10`
15. `wait 10`
16. `expect "About"`
17. `expect "Preferences"`
18. `shot file-dark`
19. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Simulate'; 'New project' over 'Help'; 'Open example' over 'Import'

![F-007](shots/721-app-menu-1920x1080-03-finding-7.png)

### F-008 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `721-app-menu` at 1920x1080. Kind: layout-maybe.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Hidden`
10. `wait 6`
11. `key Escape`
12. `wait 8`
13. `shot bar-without-menu-names`
14. `key F10`
15. `wait 10`
16. `expect "About"`
17. `expect "Preferences"`
18. `shot file-dark`
19. `check_layout`
20. `key alt+v`
21. `wait 6`
22. `expect "Reset panel layout"`
23. `shot view-dark`
24. `key alt+h`
25. `wait 6`
26. `shot help-dark`
27. `text pdf`
28. `wait 8`
29. `shot search-dark`
30. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Simulate'; 'New project' over 'Help'

![F-008](shots/721-app-menu-1920x1080-07-finding-8.png)

### F-009 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `721-app-menu` at 1920x1080. Kind: layout-maybe.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Hidden`
10. `wait 6`
11. `key Escape`
12. `wait 8`
13. `shot bar-without-menu-names`
14. `key F10`
15. `wait 10`
16. `expect "About"`
17. `expect "Preferences"`
18. `shot file-dark`
19. `check_layout`
20. `key alt+v`
21. `wait 6`
22. `expect "Reset panel layout"`
23. `shot view-dark`
24. `key alt+h`
25. `wait 6`
26. `shot help-dark`
27. `text pdf`
28. `wait 8`
29. `shot search-dark`
30. `check_layout`
31. `key Escape`
32. `wait 6`
33. `key ctrl+k`
34. `wait 6`
35. `text preferences`
36. `wait 8`
37. `key Enter`
38. `wait 10`
39. `click_text Light`
40. `wait 10`
41. `key Escape`
42. `wait 6`
43. `key F10`
44. `wait 10`
45. `shot file-light`
46. `key alt+v`
47. `wait 6`
48. `shot view-light`
49. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Simulate'; 'New project' over 'Help'

![F-009](shots/721-app-menu-1920x1080-10-finding-9.png)

### F-010 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `723-app-menu-reasons` at 1366x768. Kind: layout-maybe.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Hidden`
10. `wait 6`
11. `key Escape`
12. `wait 8`
13. `key F10`
14. `wait 10`
15. `expect "About"`
16. `click_text "Revisions, "`
17. `wait 8`
18. `shot file-no-project`
19. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Simulate'; 'New project' over 'Help'; 'Learn…' over 'Import'

![F-010](shots/723-app-menu-reasons-1366x768-02-finding-10.png)

### F-011 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `723-app-menu-reasons` at 1366x768. Kind: layout-maybe.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Hidden`
10. `wait 6`
11. `key Escape`
12. `wait 8`
13. `key F10`
14. `wait 10`
15. `expect "About"`
16. `click_text "Revisions, "`
17. `wait 8`
18. `shot file-no-project`
19. `check_layout`
20. `key Escape`
21. `wait 6`
22. `key F10`
23. `wait 10`
24. `text pdf`
25. `wait 8`
26. `shot search-pdf`
27. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Simulate'; 'New project' over 'Help'

![F-011](shots/723-app-menu-reasons-1366x768-04-finding-11.png)

### F-012 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `723-app-menu-reasons` at 1920x1080. Kind: layout-maybe.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Hidden`
10. `wait 6`
11. `key Escape`
12. `wait 8`
13. `key F10`
14. `wait 10`
15. `expect "About"`
16. `click_text "Revisions, "`
17. `wait 8`
18. `shot file-no-project`
19. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Simulate'; 'New project' over 'Help'; 'Learn…' over 'Import'

![F-012](shots/723-app-menu-reasons-1920x1080-02-finding-12.png)

### F-013 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `723-app-menu-reasons` at 1920x1080. Kind: layout-maybe.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Hidden`
10. `wait 6`
11. `key Escape`
12. `wait 8`
13. `key F10`
14. `wait 10`
15. `expect "About"`
16. `click_text "Revisions, "`
17. `wait 8`
18. `shot file-no-project`
19. `check_layout`
20. `key Escape`
21. `wait 6`
22. `key F10`
23. `wait 10`
24. `text pdf`
25. `wait 8`
26. `shot search-pdf`
27. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Simulate'; 'New project' over 'Help'

![F-013](shots/723-app-menu-reasons-1920x1080-04-finding-13.png)

### F-014 S3 `No project is open` not on screen

Scenario `9860-command-search-greyed-says-why` at 1366x768. Kind: expect.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text save as`
6. `wait 8`
7. `shot greyed-row`
8. `key Enter`
9. `wait 8`
10. `expect "No project is open"`

- Expected: a control or text containing `No project is open`
- Saw: not found in the widget tree

![F-014](shots/9860-command-search-greyed-says-why-1366x768-02-finding-14.png)

### F-015 S3 `No project is open` not on screen

Scenario `9860-command-search-greyed-says-why` at 1920x1080. Kind: expect.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text save as`
6. `wait 8`
7. `shot greyed-row`
8. `key Enter`
9. `wait 8`
10. `expect "No project is open"`

- Expected: a control or text containing `No project is open`
- Saw: not found in the widget tree

![F-015](shots/9860-command-search-greyed-says-why-1920x1080-02-finding-15.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
