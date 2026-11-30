# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 10 run(s): 10 passed, 0 failed; 6 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796077265 (unix time), source at git f43edf772d.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Parts window: Get CAD from TraceParts shows its waiting state with steps (1799-traceparts-get-cad) | Parts | 1366x768 | pass | - | 2 |
| Parts window: Get CAD from TraceParts shows its waiting state with steps (1799-traceparts-get-cad) | Parts | 1920x1080 | pass | - | 2 |
| Describe devices from parts: recipe editor, bad recipe warning, result message (1702-describe-devices-recipe) | Parts | 1366x768 | pass | F-001, F-002, F-003 | 6 |
| Describe devices from parts: recipe editor, bad recipe warning, result message (1702-describe-devices-recipe) | Parts | 1920x1080 | pass | F-004, F-005, F-006 | 6 |
| Import centre: tiles by purpose, search, detail pane, Import button (727-import-centre) | Layout | 1366x768 | pass | - | 4 |
| Import centre: tiles by purpose, search, detail pane, Import button (727-import-centre) | Layout | 1920x1080 | pass | - | 4 |
| Part tools centre: catalog, assign, describe and clean up as tiles (7373-parts-centre) | Layout | 1366x768 | pass | - | 4 |
| Part tools centre: catalog, assign, describe and clean up as tiles (7373-parts-centre) | Layout | 1920x1080 | pass | - | 4 |
| Parts table import at 700x420: the dialog fits the window and scrolls sideways (9201-parts-table-small-window) | Parts | 1366x768 | pass | - | 1 |
| Parts table import at 700x420: the dialog fits the window and scrolls sideways (9201-parts-table-small-window) | Parts | 1920x1080 | pass | - | 1 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Parts | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1702-describe-devices-recipe-1366x768-02-finding-1.png |
| F-002 | S4 | Parts | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1702-describe-devices-recipe-1366x768-04-finding-2.png |
| F-003 | S4 | Parts | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1702-describe-devices-recipe-1366x768-06-finding-3.png |
| F-004 | S4 | Parts | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1702-describe-devices-recipe-1920x1080-02-finding-4.png |
| F-005 | S4 | Parts | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1702-describe-devices-recipe-1920x1080-04-finding-5.png |
| F-006 | S4 | Parts | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1702-describe-devices-recipe-1920x1080-06-finding-6.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1702-describe-devices-recipe` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+a`
4. `wait 5`
5. `key ctrl+k`
6. `wait 6`
7. `text describe devices from parts`
8. `wait 8`
9. `key Enter`
10. `wait 10`
11. `expect "Describe devices from parts"`
12. `expect "Preview on a sample part"`
13. `expect "3-pole contactor; 9 A; 3M/1m/1b; 400 V; 4 kW; Coil: 48 V AC, 50 Hz"`
14. `shot recipe-editor-preview`
15. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Add segment' over 'Replace descriptions that are already wr...'

![F-001](shots/1702-describe-devices-recipe-1366x768-02-finding-1.png)

### F-002 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1702-describe-devices-recipe` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+a`
4. `wait 5`
5. `key ctrl+k`
6. `wait 6`
7. `text describe devices from parts`
8. `wait 8`
9. `key Enter`
10. `wait 10`
11. `expect "Describe devices from parts"`
12. `expect "Preview on a sample part"`
13. `expect "3-pole contactor; 9 A; 3M/1m/1b; 400 V; 4 kW; Coil: 48 V AC, 50 Hz"`
14. `shot recipe-editor-preview`
15. `check_layout`
16. `click_text "Coil: {coil}" TextInput`
17. `key ctrl+a`
18. `text {nope}`
19. `wait 8`
20. `expect "Segment"`
21. `shot bad-recipe-warning`
22. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Add segment' over 'Replace descriptions that are already wr...'

![F-002](shots/1702-describe-devices-recipe-1366x768-04-finding-2.png)

### F-003 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1702-describe-devices-recipe` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+a`
4. `wait 5`
5. `key ctrl+k`
6. `wait 6`
7. `text describe devices from parts`
8. `wait 8`
9. `key Enter`
10. `wait 10`
11. `expect "Describe devices from parts"`
12. `expect "Preview on a sample part"`
13. `expect "3-pole contactor; 9 A; 3M/1m/1b; 400 V; 4 kW; Coil: 48 V AC, 50 Hz"`
14. `shot recipe-editor-preview`
15. `check_layout`
16. `click_text "Coil: {coil}" TextInput`
17. `key ctrl+a`
18. `text {nope}`
19. `wait 8`
20. `expect "Segment"`
21. `shot bad-recipe-warning`
22. `check_layout`
23. `key ctrl+a`
24. `text {kind} {type}`
25. `wait 5`
26. `click_text "Replace descriptions that are already written"`
27. `wait 3`
28. `click_text "Describe selected devices"`
29. `wait 10`
30. `shot result-message`
31. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Add segment' over 'Replace descriptions that are already wr...'

![F-003](shots/1702-describe-devices-recipe-1366x768-06-finding-3.png)

### F-004 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1702-describe-devices-recipe` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+a`
4. `wait 5`
5. `key ctrl+k`
6. `wait 6`
7. `text describe devices from parts`
8. `wait 8`
9. `key Enter`
10. `wait 10`
11. `expect "Describe devices from parts"`
12. `expect "Preview on a sample part"`
13. `expect "3-pole contactor; 9 A; 3M/1m/1b; 400 V; 4 kW; Coil: 48 V AC, 50 Hz"`
14. `shot recipe-editor-preview`
15. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Add segment' over 'Replace descriptions that are already wr...'

![F-004](shots/1702-describe-devices-recipe-1920x1080-02-finding-4.png)

### F-005 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1702-describe-devices-recipe` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+a`
4. `wait 5`
5. `key ctrl+k`
6. `wait 6`
7. `text describe devices from parts`
8. `wait 8`
9. `key Enter`
10. `wait 10`
11. `expect "Describe devices from parts"`
12. `expect "Preview on a sample part"`
13. `expect "3-pole contactor; 9 A; 3M/1m/1b; 400 V; 4 kW; Coil: 48 V AC, 50 Hz"`
14. `shot recipe-editor-preview`
15. `check_layout`
16. `click_text "Coil: {coil}" TextInput`
17. `key ctrl+a`
18. `text {nope}`
19. `wait 8`
20. `expect "Segment"`
21. `shot bad-recipe-warning`
22. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Add segment' over 'Replace descriptions that are already wr...'

![F-005](shots/1702-describe-devices-recipe-1920x1080-04-finding-5.png)

### F-006 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1702-describe-devices-recipe` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+a`
4. `wait 5`
5. `key ctrl+k`
6. `wait 6`
7. `text describe devices from parts`
8. `wait 8`
9. `key Enter`
10. `wait 10`
11. `expect "Describe devices from parts"`
12. `expect "Preview on a sample part"`
13. `expect "3-pole contactor; 9 A; 3M/1m/1b; 400 V; 4 kW; Coil: 48 V AC, 50 Hz"`
14. `shot recipe-editor-preview`
15. `check_layout`
16. `click_text "Coil: {coil}" TextInput`
17. `key ctrl+a`
18. `text {nope}`
19. `wait 8`
20. `expect "Segment"`
21. `shot bad-recipe-warning`
22. `check_layout`
23. `key ctrl+a`
24. `text {kind} {type}`
25. `wait 5`
26. `click_text "Replace descriptions that are already written"`
27. `wait 3`
28. `click_text "Describe selected devices"`
29. `wait 10`
30. `shot result-message`
31. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Add segment' over 'Replace descriptions that are already wr...'

![F-006](shots/1702-describe-devices-recipe-1920x1080-06-finding-6.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.

Run on head f43edf77 at 1366x768 and 1920x1080: 1799, 1702, 727, 7373, 9201 (10 runs, 0 failed). The S4 findings are the start screen behind the modal and docked dialogs overlapping on purpose, as on clean main. Pictures: /mnt/project-files/qa/pr2042-f43edf77/shots.
