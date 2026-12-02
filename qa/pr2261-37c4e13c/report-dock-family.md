# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 49 run(s): 48 passed, 1 failed; 19 finding(s) (8 blocking, S1 to S3).

Program: `/tmp/ctarget/debug/kopercad`, built 1796225152 (unix time), source at git 2e61ee4193.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Opening a docked panel (Preferences) after drawing leaves the zoom and the drawing where they were (21601-docked-panel-keeps-the-zoom) | Schematic | 1366x768 | pass | - | 1 |
| (1920) Opening a docked panel (Preferences) after drawing leaves the zoom and the drawing where they were (21602-docked-panel-keeps-the-zoom-1920) | Schematic | 1920x1080 | pass | - | 1 |
| 3D Heat vents: the Cooling selection proposes a fan and the Vents panel adds it (110-3d-heat-vents-cooling) | 3D | 1280x688 | pass | F-001, F-002, F-003 | 6 |
| 3D Heat vents: the Cooling selection proposes a fan and the Vents panel adds it (110-3d-heat-vents-cooling) | 3D | 1366x768 | pass | F-004, F-005 | 5 |
| 3D Heat vents: the Cooling selection proposes a fan and the Vents panel adds it (110-3d-heat-vents-cooling) | 3D | 1920x1080 | pass | - | 3 |
| Pages navigator flyout: drag by its title bar, resize from its corner, View > Reset panel layout (1100-navigator-moves-and-resizes) | Windows | 1366x768 | pass | - | 4 |
| Pinned navigator column at 1920x1080: its edge is dragged wider and View > Reset panel layout restores 248 pt (1100b-navigator-column-1920) | Windows | 1920x1080 | pass | - | 3 |
| Dialogs are windows: Preferences opens on screen, moves by its title bar and resizes (1101-dialogs-move-and-resize) | Windows | 1366x768 | pass | - | 3 |
| Dialogs are windows at 1920x1080: Preferences moves by its title bar and resizes (1101b-dialogs-move-and-resize-1920) | Windows | 1920x1080 | pass | - | 4 |
| Tool dock: drag it by its background, it stays put; View > Reset panel layout brings it home (1102-tool-dock-drag) | Windows | 1366x768 | pass | - | 3 |
| Tool dock at 1920x1080: drag it by its background, it stays; View > Reset panel layout brings it home (1102b-tool-dock-drag-1920) | Windows | 1920x1080 | pass | - | 3 |
| Windows at 1366x768: dragged to the screen edge, resized to the minimum, Reset panel layout recovers them, the dock stays on screen (1103-windows-edges-1366) | Windows | 1366x768 | pass | - | 8 |
| Windows at 1920x1080: dragged to the screen edge, resized to the minimum, Reset panel layout recovers them, the dock stays on screen (1104-windows-edges-1920) | Windows | 1920x1080 | pass | - | 8 |
| Save changes? at its smallest width (1366): title, text and Save, Don't save, Cancel stay in view (1105-save-changes-minimum-1366) | Windows | 1366x768 | pass | - | 3 |
| Save changes? at its smallest width (1920): title, text and Save, Don't save, Cancel stay in view (1106-save-changes-minimum-1920) | Windows | 1920x1080 | fail | F-006, F-007, F-008, F-009, F-010, F-011, F-012, F-013 | 11 |
| 3D Heat vents (1920): the row under the pointer marks its opening (111-3d-heat-vents-hover-1920) | 3D | 1920x1080 | pass | - | 3 |
| Double click on a title bar maximises a window and a second one restores it (Pages flyout, Preferences) (1110-maximise-by-double-click) | Windows | 1366x768 | pass | - | 6 |
| Double click on a title bar maximises a window and a second one restores it (Preferences, 1920x1080) (1111-maximise-by-double-click-1920) | Windows | 1920x1080 | pass | - | 3 |
| Double click on a splitter gives the panel its usual size back (pinned Pages column at 1920x1080) (1112-splitter-double-click-resets) | Windows | 1920x1080 | pass | - | 3 |
| 3D Heat: the status line sits on its own row, and the Cooling advice window shows its notes once (112-3d-heat-panel-row-and-advice) | 3D | 1280x688 | pass | F-014 | 4 |
| 3D Heat: the status line sits on its own row, and the Cooling advice window shows its notes once (112-3d-heat-panel-row-and-advice) | 3D | 1366x768 | pass | - | 3 |
| 3D Heat: the status line sits on its own row, and the Cooling advice window shows its notes once (112-3d-heat-panel-row-and-advice) | 3D | 1920x1080 | pass | - | 3 |
| Dock the Inspector with its title-bar buttons, move it between edges and float it again (1366x768) (1120-dock-inspector) | Windows | 1366x768 | pass | - | 5 |
| Drag the Inspector's title bar to the left edge to dock it, drag the slot wider and double click its edge to reset (1366x768) (1121-dock-by-dragging) | Windows | 1366x768 | pass | - | 3 |
| Drag the Inspector's title bar to the left edge of the canvas to dock it next to the pinned Pages column, drag the slot wider and double click its edge to reset (1920x1080) (1122-dock-by-dragging-1920) | Windows | 1920x1080 | pass | - | 3 |
| Dock the Inspector with its title-bar buttons, move it between edges and float it again (1920x1080) (1123-dock-inspector-1920) | Windows | 1920x1080 | pass | - | 5 |
| A hint on a window's title bar says a double click maximises it, and restores it (Pages flyout, 1366x768) (1130-title-hint-double-click) | Windows | 1366x768 | pass | - | 2 |
| A hint on a window's title bar says a double click maximises it, and restores it (Preferences, 1920x1080) (1131-title-hint-double-click-1920) | Windows | 1920x1080 | pass | - | 2 |
| Two docked panels share an edge: drag the divider between them, double click it to make them equal (1366x768) (1132-docked-panels-share-an-edge) | Windows | 1366x768 | pass | - | 3 |
| Two docked panels share an edge: drag the divider between them, double click it to make them equal (1920x1080) (1133-docked-panels-share-an-edge-1920) | Windows | 1920x1080 | pass | F-015, F-016, F-017 | 6 |
| The pinned Pages column moves to the right side of the window and back with the arrow in its header (1920x1080) (1134-pages-column-to-the-right-1920) | Windows | 1920x1080 | pass | - | 3 |
| Pages docks as a pane of the left strip with the button in its header, moves to the right strip and floats back to the column (1366x768) (1135-pages-docks-as-a-pane-1366) | Windows | 1366x768 | pass | - | 3 |
| Pages docks as a pane of the left strip with the button in its header, moves to the right strip and floats back to the column (1920x1080) (1135b-pages-docks-as-a-pane-1920) | Windows | 1920x1080 | pass | - | 3 |
| The Reports list docks as a pane of the left strip with the button in its header and floats back to its column (1366x768) (1136-reports-list-docks-as-a-pane-1366) | Windows | 1366x768 | pass | - | 3 |
| The Reports list docks as a pane of the left strip with the button in its header and floats back to its column (1920x1080) (1136b-reports-list-docks-as-a-pane-1920) | Windows | 1920x1080 | pass | - | 3 |
| A command window opens docked in the right strip, folds up to its title, unfolds, and Escape closes it (1366x768) (1140-command-window-docks-right-and-folds) | Windows | 1366x768 | pass | - | 4 |
| A command window opens docked in the right strip, folds up to its title, unfolds, and Escape closes it (1920x1080) (1141-command-window-docks-right-and-folds-1920) | Windows | 1920x1080 | pass | - | 4 |
| A settings form (Preferences) opens docked in the right strip, folds, and its close button cancels (1366x768) (1142-form-docks-right-and-cancels) | Windows | 1366x768 | pass | - | 3 |
| A settings form (Preferences) opens docked in the right strip, folds, and its close button cancels (1920x1080) (1143-form-docks-right-and-cancels-1920) | Windows | 1920x1080 | pass | - | 3 |
| A card (Inspector) docked right folds up to its title and unfolds (1366x768) (1144-card-docks-right-and-folds) | Windows | 1366x768 | pass | - | 3 |
| Properties of the selection opens docked right, folds and unfolds (1366x768) (1145-selection-sheet-docks-and-folds) | Windows | 1366x768 | pass | - | 3 |
| Rename terminals opens docked right, folds, and its close button with text typed cancels (1366x768) (1146-terminal-edit-docks-folds-and-cancels) | Windows | 1366x768 | pass | - | 5 |
| The Defects and walk-throughs card docks at the right edge, folds and unfolds (1366x768) (1147-defects-card-docks-and-folds) | Windows | 1366x768 | pass | - | 4 |
| Print preview (a wide window) stays floating, and Escape closes it (1366x768) (1149-wide-window-floats-and-escape-closes) | Windows | 1366x768 | pass | F-018 | 3 |
| Ask Claude opens docked in the right strip (1366x768) (1150-ask-claude-docks) | Windows | 1366x768 | pass | - | 3 |
| Four command windows open at once stack in the right strip and each pane keeps a usable height (1366x768) (1151-four-windows-docked-at-once) | Windows | 1366x768 | pass | F-019 | 2 |
| Save changes? is a question: it stays modal with no dock buttons (1366x768) (1152-save-changes-stays-modal) | Windows | 1366x768 | pass | - | 1 |
| Ask Claude opens docked in the right strip (1920x1080) (1153-ask-claude-docks-1920) | Windows | 1920x1080 | pass | - | 3 |
| Pages: new page after this sorts in place, structure filter, Properties refuses a dot (20160-pages-and-coil-click) | Schematic | 1366x768 | pass | - | 6 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | 3D | 1280x688 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/110-3d-heat-vents-cooling-1280x688-02-finding-1.png |
| F-002 | S4 | 3D | 1280x688 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/110-3d-heat-vents-cooling-1280x688-04-finding-2.png |
| F-003 | S4 | 3D | 1280x688 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/110-3d-heat-vents-cooling-1280x688-06-finding-3.png |
| F-004 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/110-3d-heat-vents-cooling-1366x768-03-finding-4.png |
| F-005 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/110-3d-heat-vents-cooling-1366x768-05-finding-5.png |
| F-006 | S3 | Windows | 1920x1080 | `K1` not in the project data | shots/1106-save-changes-minimum-1920-1920x1080-01-finding-6.png |
| F-007 | S3 | Windows | 1920x1080 | `Unsaved changes` not on screen | shots/1106-save-changes-minimum-1920-1920x1080-02-finding-7.png |
| F-008 | S3 | Windows | 1920x1080 | `Save changes?` not on screen | shots/1106-save-changes-minimum-1920-1920x1080-04-finding-8.png |
| F-009 | S3 | Windows | 1920x1080 | `Don't save` not on screen | shots/1106-save-changes-minimum-1920-1920x1080-05-finding-9.png |
| F-010 | S3 | Windows | 1920x1080 | `Save changes?` not on screen | shots/1106-save-changes-minimum-1920-1920x1080-06-finding-10.png |
| F-011 | S3 | Windows | 1920x1080 | `Save changes?` not on screen | shots/1106-save-changes-minimum-1920-1920x1080-08-finding-11.png |
| F-012 | S3 | Windows | 1920x1080 | `Cancel` not on screen | shots/1106-save-changes-minimum-1920-1920x1080-09-finding-12.png |
| F-013 | S3 | Windows | 1920x1080 | step failed: click_text Cancel | shots/1106-save-changes-minimum-1920-1920x1080-11-finding-13.png |
| F-014 | S4 | 3D | 1280x688 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/112-3d-heat-panel-row-and-advice-1280x688-02-finding-14.png |
| F-015 | S4 | Windows | 1920x1080 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1133-docked-panels-share-an-edge-1920-1920x1080-02-finding-15.png |
| F-016 | S4 | Windows | 1920x1080 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1133-docked-panels-share-an-edge-1920-1920x1080-04-finding-16.png |
| F-017 | S4 | Windows | 1920x1080 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1133-docked-panels-share-an-edge-1920-1920x1080-06-finding-17.png |
| F-018 | S4 | Windows | 1366x768 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1149-wide-window-floats-and-escape-closes-1366x768-02-finding-18.png |
| F-019 | S4 | Windows | 1366x768 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1151-four-windows-docked-at-once-1366x768-02-finding-19.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `110-3d-heat-vents-cooling` at 1280x688. Kind: layout-maybe.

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
21. `wait_s 200`
22. `expect_not "Preliminary"`
23. `move 700 650`
24. `wait 10`
25. `click_text "Cooling selection"`
26. `wait 10`
27. `shot proposal`
28. `expect "Cooling selection proposes"`
29. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Off' over ''

![F-001](shots/110-3d-heat-vents-cooling-1280x688-02-finding-1.png)

### F-002 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `110-3d-heat-vents-cooling` at 1280x688. Kind: layout-maybe.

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
21. `wait_s 200`
22. `expect_not "Preliminary"`
23. `move 700 650`
24. `wait 10`
25. `click_text "Cooling selection"`
26. `wait 10`
27. `shot proposal`
28. `expect "Cooling selection proposes"`
29. `check_layout`
30. `click_text "Add the filter fan and a grille to the cabinet"`
31. `wait 20`
32. `shot added`
33. `expect "Already added"`
34. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '3D hints' over 'Undo'; 'Streamlines' over ''

![F-002](shots/110-3d-heat-vents-cooling-1280x688-04-finding-2.png)

### F-003 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `110-3d-heat-vents-cooling` at 1280x688. Kind: layout-maybe.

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
21. `wait_s 200`
22. `expect_not "Preliminary"`
23. `move 700 650`
24. `wait 10`
25. `click_text "Cooling selection"`
26. `wait 10`
27. `shot proposal`
28. `expect "Cooling selection proposes"`
29. `check_layout`
30. `click_text "Add the filter fan and a grille to the cabinet"`
31. `wait 20`
32. `shot added`
33. `expect "Already added"`
34. `check_layout`
35. `key ctrl+k`
36. `wait 6`
37. `text preferences`
38. `wait 8`
39. `key Enter`
40. `wait 10`
41. `click_text Light`
42. `wait 10`
43. `key Escape`
44. `wait 20`
45. `shot added-light`
46. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '3D hints' over 'Undo'; 'Streamlines' over ''

![F-003](shots/110-3d-heat-vents-cooling-1280x688-06-finding-3.png)

### F-004 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `110-3d-heat-vents-cooling` at 1366x768. Kind: layout-maybe.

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
21. `wait_s 200`
22. `expect_not "Preliminary"`
23. `move 700 650`
24. `wait 10`
25. `click_text "Cooling selection"`
26. `wait 10`
27. `shot proposal`
28. `expect "Cooling selection proposes"`
29. `check_layout`
30. `click_text "Add the filter fan and a grille to the cabinet"`
31. `wait 20`
32. `shot added`
33. `expect "Already added"`
34. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-004](shots/110-3d-heat-vents-cooling-1366x768-03-finding-4.png)

### F-005 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `110-3d-heat-vents-cooling` at 1366x768. Kind: layout-maybe.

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
21. `wait_s 200`
22. `expect_not "Preliminary"`
23. `move 700 650`
24. `wait 10`
25. `click_text "Cooling selection"`
26. `wait 10`
27. `shot proposal`
28. `expect "Cooling selection proposes"`
29. `check_layout`
30. `click_text "Add the filter fan and a grille to the cabinet"`
31. `wait 20`
32. `shot added`
33. `expect "Already added"`
34. `check_layout`
35. `key ctrl+k`
36. `wait 6`
37. `text preferences`
38. `wait 8`
39. `key Enter`
40. `wait 10`
41. `click_text Light`
42. `wait 10`
43. `key Escape`
44. `wait 20`
45. `shot added-light`
46. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-005](shots/110-3d-heat-vents-cooling-1366x768-05-finding-5.png)

### F-006 S3 `K1` not in the project data

Scenario `1106-save-changes-minimum-1920` at 1920x1080. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+n`
3. `wait 20`
4. `key q`
5. `wait 4`
6. `text circuit breaker`
7. `wait 6`
8. `click_text "Miniature circuit breaker, 3-pole" Button`
9. `wait 6`
10. `click 450 200`
11. `wait 6`
12. `key Escape`
13. `answer_dialog ~/Documents/KoperCAD/unsaved-edits.kopercad`
14. `key ctrl+s`
15. `wait 20`
16. `expect_file ~/Documents/KoperCAD/unsaved-edits.kopercad 4000`
17. `expect "Saved"`
18. `key q`
19. `wait 4`
20. `text contactor`
21. `wait 6`
22. `click_text "Contactor main contacts, 3-pole" Button`
23. `wait 6`
24. `click 450 350`
25. `wait 6`
26. `key Escape`
27. `expect_scene K1`

- Expected: the scene dump contains `K1`
- Saw: not found

![F-006](shots/1106-save-changes-minimum-1920-1920x1080-01-finding-6.png)

### F-007 S3 `Unsaved changes` not on screen

Scenario `1106-save-changes-minimum-1920` at 1920x1080. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+n`
3. `wait 20`
4. `key q`
5. `wait 4`
6. `text circuit breaker`
7. `wait 6`
8. `click_text "Miniature circuit breaker, 3-pole" Button`
9. `wait 6`
10. `click 450 200`
11. `wait 6`
12. `key Escape`
13. `answer_dialog ~/Documents/KoperCAD/unsaved-edits.kopercad`
14. `key ctrl+s`
15. `wait 20`
16. `expect_file ~/Documents/KoperCAD/unsaved-edits.kopercad 4000`
17. `expect "Saved"`
18. `key q`
19. `wait 4`
20. `text contactor`
21. `wait 6`
22. `click_text "Contactor main contacts, 3-pole" Button`
23. `wait 6`
24. `click 450 350`
25. `wait 6`
26. `key Escape`
27. `expect_scene K1`
28. `expect "Unsaved changes"`

- Expected: a control or text containing `Unsaved changes`
- Saw: not found in the widget tree

![F-007](shots/1106-save-changes-minimum-1920-1920x1080-02-finding-7.png)

### F-008 S3 `Save changes?` not on screen

Scenario `1106-save-changes-minimum-1920` at 1920x1080. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+n`
3. `wait 20`
4. `key q`
5. `wait 4`
6. `text circuit breaker`
7. `wait 6`
8. `click_text "Miniature circuit breaker, 3-pole" Button`
9. `wait 6`
10. `click 450 200`
11. `wait 6`
12. `key Escape`
13. `answer_dialog ~/Documents/KoperCAD/unsaved-edits.kopercad`
14. `key ctrl+s`
15. `wait 20`
16. `expect_file ~/Documents/KoperCAD/unsaved-edits.kopercad 4000`
17. `expect "Saved"`
18. `key q`
19. `wait 4`
20. `text contactor`
21. `wait 6`
22. `click_text "Contactor main contacts, 3-pole" Button`
23. `wait 6`
24. `click 450 350`
25. `wait 6`
26. `key Escape`
27. `expect_scene K1`
28. `expect "Unsaved changes"`
29. `shot edited-not-saved`
30. `key ctrl+k`
31. `wait 6`
32. `text close project`
33. `wait 8`
34. `key Enter`
35. `wait 20`
36. `expect "Save changes?"`

- Expected: a control or text containing `Save changes?`
- Saw: not found in the widget tree

![F-008](shots/1106-save-changes-minimum-1920-1920x1080-04-finding-8.png)

### F-009 S3 `Don't save` not on screen

Scenario `1106-save-changes-minimum-1920` at 1920x1080. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+n`
3. `wait 20`
4. `key q`
5. `wait 4`
6. `text circuit breaker`
7. `wait 6`
8. `click_text "Miniature circuit breaker, 3-pole" Button`
9. `wait 6`
10. `click 450 200`
11. `wait 6`
12. `key Escape`
13. `answer_dialog ~/Documents/KoperCAD/unsaved-edits.kopercad`
14. `key ctrl+s`
15. `wait 20`
16. `expect_file ~/Documents/KoperCAD/unsaved-edits.kopercad 4000`
17. `expect "Saved"`
18. `key q`
19. `wait 4`
20. `text contactor`
21. `wait 6`
22. `click_text "Contactor main contacts, 3-pole" Button`
23. `wait 6`
24. `click 450 350`
25. `wait 6`
26. `key Escape`
27. `expect_scene K1`
28. `expect "Unsaved changes"`
29. `shot edited-not-saved`
30. `key ctrl+k`
31. `wait 6`
32. `text close project`
33. `wait 8`
34. `key Enter`
35. `wait 20`
36. `expect "Save changes?"`
37. `expect "Don't save"`

- Expected: a control or text containing `Don't save`
- Saw: not found in the widget tree

![F-009](shots/1106-save-changes-minimum-1920-1920x1080-05-finding-9.png)

### F-010 S3 `Save changes?` not on screen

Scenario `1106-save-changes-minimum-1920` at 1920x1080. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+n`
3. `wait 20`
4. `key q`
5. `wait 4`
6. `text circuit breaker`
7. `wait 6`
8. `click_text "Miniature circuit breaker, 3-pole" Button`
9. `wait 6`
10. `click 450 200`
11. `wait 6`
12. `key Escape`
13. `answer_dialog ~/Documents/KoperCAD/unsaved-edits.kopercad`
14. `key ctrl+s`
15. `wait 20`
16. `expect_file ~/Documents/KoperCAD/unsaved-edits.kopercad 4000`
17. `expect "Saved"`
18. `key q`
19. `wait 4`
20. `text contactor`
21. `wait 6`
22. `click_text "Contactor main contacts, 3-pole" Button`
23. `wait 6`
24. `click 450 350`
25. `wait 6`
26. `key Escape`
27. `expect_scene K1`
28. `expect "Unsaved changes"`
29. `shot edited-not-saved`
30. `key ctrl+k`
31. `wait 6`
32. `text close project`
33. `wait 8`
34. `key Enter`
35. `wait 20`
36. `expect "Save changes?"`
37. `expect "Don't save"`
38. `expect "Save changes?"`

- Expected: a control or text containing `Save changes?`
- Saw: not found in the widget tree

![F-010](shots/1106-save-changes-minimum-1920-1920x1080-06-finding-10.png)

### F-011 S3 `Save changes?` not on screen

Scenario `1106-save-changes-minimum-1920` at 1920x1080. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+n`
3. `wait 20`
4. `key q`
5. `wait 4`
6. `text circuit breaker`
7. `wait 6`
8. `click_text "Miniature circuit breaker, 3-pole" Button`
9. `wait 6`
10. `click 450 200`
11. `wait 6`
12. `key Escape`
13. `answer_dialog ~/Documents/KoperCAD/unsaved-edits.kopercad`
14. `key ctrl+s`
15. `wait 20`
16. `expect_file ~/Documents/KoperCAD/unsaved-edits.kopercad 4000`
17. `expect "Saved"`
18. `key q`
19. `wait 4`
20. `text contactor`
21. `wait 6`
22. `click_text "Contactor main contacts, 3-pole" Button`
23. `wait 6`
24. `click 450 350`
25. `wait 6`
26. `key Escape`
27. `expect_scene K1`
28. `expect "Unsaved changes"`
29. `shot edited-not-saved`
30. `key ctrl+k`
31. `wait 6`
32. `text close project`
33. `wait 8`
34. `key Enter`
35. `wait 20`
36. `expect "Save changes?"`
37. `expect "Don't save"`
38. `expect "Save changes?"`
39. `shot asks-home`
40. `drag 1157 528 200 528`
41. `wait 10`
42. `expect "Save changes?"`

- Expected: a control or text containing `Save changes?`
- Saw: not found in the widget tree

![F-011](shots/1106-save-changes-minimum-1920-1920x1080-08-finding-11.png)

### F-012 S3 `Cancel` not on screen

Scenario `1106-save-changes-minimum-1920` at 1920x1080. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+n`
3. `wait 20`
4. `key q`
5. `wait 4`
6. `text circuit breaker`
7. `wait 6`
8. `click_text "Miniature circuit breaker, 3-pole" Button`
9. `wait 6`
10. `click 450 200`
11. `wait 6`
12. `key Escape`
13. `answer_dialog ~/Documents/KoperCAD/unsaved-edits.kopercad`
14. `key ctrl+s`
15. `wait 20`
16. `expect_file ~/Documents/KoperCAD/unsaved-edits.kopercad 4000`
17. `expect "Saved"`
18. `key q`
19. `wait 4`
20. `text contactor`
21. `wait 6`
22. `click_text "Contactor main contacts, 3-pole" Button`
23. `wait 6`
24. `click 450 350`
25. `wait 6`
26. `key Escape`
27. `expect_scene K1`
28. `expect "Unsaved changes"`
29. `shot edited-not-saved`
30. `key ctrl+k`
31. `wait 6`
32. `text close project`
33. `wait 8`
34. `key Enter`
35. `wait 20`
36. `expect "Save changes?"`
37. `expect "Don't save"`
38. `expect "Save changes?"`
39. `shot asks-home`
40. `drag 1157 528 200 528`
41. `wait 10`
42. `expect "Save changes?"`
43. `expect "Cancel"`

- Expected: a control or text containing `Cancel`
- Saw: not found in the widget tree

![F-012](shots/1106-save-changes-minimum-1920-1920x1080-09-finding-12.png)

### F-013 S3 step failed: click_text Cancel

Scenario `1106-save-changes-minimum-1920` at 1920x1080. Kind: step.

Steps:

1. `fresh`
2. `key ctrl+n`
3. `wait 20`
4. `key q`
5. `wait 4`
6. `text circuit breaker`
7. `wait 6`
8. `click_text "Miniature circuit breaker, 3-pole" Button`
9. `wait 6`
10. `click 450 200`
11. `wait 6`
12. `key Escape`
13. `answer_dialog ~/Documents/KoperCAD/unsaved-edits.kopercad`
14. `key ctrl+s`
15. `wait 20`
16. `expect_file ~/Documents/KoperCAD/unsaved-edits.kopercad 4000`
17. `expect "Saved"`
18. `key q`
19. `wait 4`
20. `text contactor`
21. `wait 6`
22. `click_text "Contactor main contacts, 3-pole" Button`
23. `wait 6`
24. `click 450 350`
25. `wait 6`
26. `key Escape`
27. `expect_scene K1`
28. `expect "Unsaved changes"`
29. `shot edited-not-saved`
30. `key ctrl+k`
31. `wait 6`
32. `text close project`
33. `wait 8`
34. `key Enter`
35. `wait 20`
36. `expect "Save changes?"`
37. `expect "Don't save"`
38. `expect "Save changes?"`
39. `shot asks-home`
40. `drag 1157 528 200 528`
41. `wait 10`
42. `expect "Save changes?"`
43. `expect "Cancel"`
44. `shot save-changes-minimum`
45. `check_layout`
46. `click_text Cancel`

- Expected: the step runs
- Saw: no enabled widget labelled `Cancel` (match 1)

![F-013](shots/1106-save-changes-minimum-1920-1920x1080-11-finding-13.png)

### F-014 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-014](shots/112-3d-heat-panel-row-and-advice-1280x688-02-finding-14.png)

### F-015 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1133-docked-panels-share-an-edge-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click 585 312`
4. `wait 40`
5. `click 1863 112`
6. `wait 30`
7. `key ctrl+k`
8. `wait 4`
9. `text review notes`
10. `wait 6`
11. `key Enter`
12. `wait 30`
13. `click 1573 112`
14. `wait 30`
15. `expect "No notes yet"`
16. `shot two-panes`
17. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over ''; '=A1+CAB-K1' over 'Open 0'; '=A1+CAB-K1' over 'Resolved 0'; '=A1+CAB-K1' over 'All 0'; '=A1+CAB-K1' over ' Note'

![F-015](shots/1133-docked-panels-share-an-edge-1920-1920x1080-02-finding-15.png)

### F-016 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1133-docked-panels-share-an-edge-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click 585 312`
4. `wait 40`
5. `click 1863 112`
6. `wait 30`
7. `key ctrl+k`
8. `wait 4`
9. `text review notes`
10. `wait 6`
11. `key Enter`
12. `wait 30`
13. `click 1573 112`
14. `wait 30`
15. `expect "No notes yet"`
16. `shot two-panes`
17. `check_layout`
18. `drag 1760 546 1760 700`
19. `wait 20`
20. `shot divider-moved`
21. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over ''; '=A1+CAB-K1' over 'Open 0'; '=A1+CAB-K1' over 'Resolved 0'; '=A1+CAB-K1' over 'All 0'; '=A1+CAB-K1' over ' Note'

![F-016](shots/1133-docked-panels-share-an-edge-1920-1920x1080-04-finding-16.png)

### F-017 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1133-docked-panels-share-an-edge-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click 585 312`
4. `wait 40`
5. `click 1863 112`
6. `wait 30`
7. `key ctrl+k`
8. `wait 4`
9. `text review notes`
10. `wait 6`
11. `key Enter`
12. `wait 30`
13. `click 1573 112`
14. `wait 30`
15. `expect "No notes yet"`
16. `shot two-panes`
17. `check_layout`
18. `drag 1760 546 1760 700`
19. `wait 20`
20. `shot divider-moved`
21. `check_layout`
22. `double_click 1760 700`
23. `wait 20`
24. `shot divider-reset`
25. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over ''; '=A1+CAB-K1' over 'Open 0'; '=A1+CAB-K1' over 'Resolved 0'; '=A1+CAB-K1' over 'All 0'; '=A1+CAB-K1' over ' Note'

![F-017](shots/1133-docked-panels-share-an-edge-1920-1920x1080-06-finding-17.png)

### F-018 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1149-wide-window-floats-and-escape-closes` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 5`
5. `text print`
6. `wait 10`
7. `key enter`
8. `wait 40`
9. `expect "Print preview and plot sets"`
10. `shot print-preview-floating`
11. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '50  Cable diagram' over 'Design checks as a last page'; 'Fit to page' over 'Save PDF (11 pages, with checks)'; 'Fixed' over 'Save PDF (11 pages, with checks)'

![F-018](shots/1149-wide-window-floats-and-escape-closes-1366x768-02-finding-18.png)

### F-019 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1151-four-windows-docked-at-once` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `key ctrl+k`
4. `wait 4`
5. `text standards check`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `key ctrl+k`
10. `wait 4`
11. `text electrical inputs`
12. `wait 6`
13. `key Enter`
14. `wait 30`
15. `key ctrl+k`
16. `wait 4`
17. `text wire numbering`
18. `wait 6`
19. `key Enter`
20. `wait 30`
21. `key ctrl+k`
22. `wait 6`
23. `text ask claude`
24. `wait 8`
25. `key Enter`
26. `wait 40`
27. `shot four-windows`
28. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Save as web page' over '400'; '' over 'p1.1'; 'Help' over 'p1.1'

![F-019](shots/1151-four-windows-docked-at-once-1366x768-02-finding-19.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
