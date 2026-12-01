Run with source at git 1cf65825 (clean main; scenario files copied in). Same sizes.

# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 9 run(s): 2 passed, 7 failed; 10 finding(s) (9 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796145482 (unix time), source at git 1cf658251d.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Cabinet: Place all says why it could not use an empty rail (21260-place-all-reuses-empty-rail) | Cabinet | 1366x768 | fail | F-001 | 3 |
| Cabinet: Place all says why it could not use an empty rail (21260-place-all-reuses-empty-rail) | Cabinet | 1920x1080 | fail | F-002 | 3 |
| Cabinet: Place all moves the first row onto a hand-added empty rail (21261-place-all-reuses-empty-rail-fits) | Cabinet | 1366x768 | fail | F-003 | 4 |
| Cabinet: Place all moves the first row onto a hand-added empty rail (21261-place-all-reuses-empty-rail-fits) | Cabinet | 1920x1080 | fail | F-004 | 4 |
| Cabinet: the docked Rails and ducts window keeps Trim and Cut to length in view (21262-rails-window-docked-trim-cut) | Cabinet | 1366x768 | pass | - | 2 |
| Cabinet: the docked Rails and ducts window keeps Trim and Cut to length in view (21262-rails-window-docked-trim-cut) | Cabinet | 1920x1080 | pass | - | 2 |
| Cabinet: the docked Rails and ducts window keeps Trim and Cut to length in view (21262-rails-window-docked-trim-cut) | Cabinet | 960x640 | fail | F-005, F-006, F-007, F-008 | 5 |
| Cabinet: the plate draws its wiring openings and says the ring is a planning value (21263-plate-shows-wiring-openings-1366) | Cabinet | 1366x768 | fail | F-009 | 3 |
| Cabinet: the plate draws its wiring openings and says the ring is a planning value (21264-plate-shows-wiring-openings-1920) | Cabinet | 1920x1080 | fail | F-010 | 3 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Cabinet | 1366x768 | `Empty rail at 40 mm not used` not on screen | shots/21260-place-all-reuses-empty-rail-1366x768-03-finding-1.png |
| F-002 | S3 | Cabinet | 1920x1080 | `Empty rail at 40 mm not used` not on screen | shots/21260-place-all-reuses-empty-rail-1920x1080-03-finding-2.png |
| F-003 | S3 | Cabinet | 1366x768 | `Rail 96` is on screen | shots/21261-place-all-reuses-empty-rail-fits-1366x768-04-finding-3.png |
| F-004 | S3 | Cabinet | 1920x1080 | `Rail 96` is on screen | shots/21261-place-all-reuses-empty-rail-fits-1920x1080-04-finding-4.png |
| F-005 | S3 | Cabinet | 960x640 | `Trim at point` not on screen | shots/21262-rails-window-docked-trim-cut-960x640-02-finding-5.png |
| F-006 | S3 | Cabinet | 960x640 | `Cut to length` not on screen | shots/21262-rails-window-docked-trim-cut-960x640-03-finding-6.png |
| F-007 | S4 | Cabinet | 960x640 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/21262-rails-window-docked-trim-cut-960x640-04-finding-7.png |
| F-008 | S3 | Cabinet | 960x640 | step failed: click_text "Cut to length" | shots/21262-rails-window-docked-trim-cut-960x640-05-finding-8.png |
| F-009 | S3 | Cabinet | 1366x768 | `planning clearance` not on screen | shots/21263-plate-shows-wiring-openings-1366-1366x768-03-finding-9.png |
| F-010 | S3 | Cabinet | 1920x1080 | `planning clearance` not on screen | shots/21264-plate-shows-wiring-openings-1920-1920x1080-03-finding-10.png |

### F-001 S3 `Empty rail at 40 mm not used` not on screen

Scenario `21260-place-all-reuses-empty-rail` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-unplaced-plate.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Rails and ducts"`
6. `wait 10`
7. `click_text "Add DIN rail"`
8. `wait 10`
9. `shot rail-added`
10. `key Escape`
11. `key ctrl+shift+p`
12. `wait 40`
13. `shot preview`
14. `expect "Empty rail at 40 mm not used"`

- Expected: a control or text containing `Empty rail at 40 mm not used`
- Saw: not found in the widget tree

![F-001](shots/21260-place-all-reuses-empty-rail-1366x768-03-finding-1.png)

### F-002 S3 `Empty rail at 40 mm not used` not on screen

Scenario `21260-place-all-reuses-empty-rail` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-unplaced-plate.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Rails and ducts"`
6. `wait 10`
7. `click_text "Add DIN rail"`
8. `wait 10`
9. `shot rail-added`
10. `key Escape`
11. `key ctrl+shift+p`
12. `wait 40`
13. `shot preview`
14. `expect "Empty rail at 40 mm not used"`

- Expected: a control or text containing `Empty rail at 40 mm not used`
- Saw: not found in the widget tree

![F-002](shots/21260-place-all-reuses-empty-rail-1920x1080-03-finding-2.png)

### F-003 S3 `Rail 96` is on screen

Scenario `21261-place-all-reuses-empty-rail-fits` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-unplaced-plate.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Rails and ducts"`
6. `wait 10`
7. `click_text "Add DIN rail"`
8. `wait 10`
9. `click_text "580 mm"`
10. `key ctrl+a`
11. `text 535`
12. `key Return`
13. `wait 5`
14. `click_text "10 mm"`
15. `key ctrl+a`
16. `text 55`
17. `key Return`
18. `wait 5`
19. `click_text "40 mm"`
20. `key ctrl+a`
21. `text 55`
22. `key Return`
23. `wait 5`
24. `shot rail-set`
25. `tree mm`
26. `key Escape`
27. `key ctrl+shift+p`
28. `wait 40`
29. `shot preview`
30. `expect_not "Empty rail at"`
31. `click_text "Accept"`
32. `wait 40`
33. `shot after`
34. `click_text "Rails and ducts"`
35. `wait 10`
36. `tree "Rail 9"`
37. `expect_not "Rail 96"`

- Expected: nothing containing `Rail 96`
- Saw: found in the widget tree

![F-003](shots/21261-place-all-reuses-empty-rail-fits-1366x768-04-finding-3.png)

### F-004 S3 `Rail 96` is on screen

Scenario `21261-place-all-reuses-empty-rail-fits` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-unplaced-plate.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Rails and ducts"`
6. `wait 10`
7. `click_text "Add DIN rail"`
8. `wait 10`
9. `click_text "580 mm"`
10. `key ctrl+a`
11. `text 535`
12. `key Return`
13. `wait 5`
14. `click_text "10 mm"`
15. `key ctrl+a`
16. `text 55`
17. `key Return`
18. `wait 5`
19. `click_text "40 mm"`
20. `key ctrl+a`
21. `text 55`
22. `key Return`
23. `wait 5`
24. `shot rail-set`
25. `tree mm`
26. `key Escape`
27. `key ctrl+shift+p`
28. `wait 40`
29. `shot preview`
30. `expect_not "Empty rail at"`
31. `click_text "Accept"`
32. `wait 40`
33. `shot after`
34. `click_text "Rails and ducts"`
35. `wait 10`
36. `tree "Rail 9"`
37. `expect_not "Rail 96"`

- Expected: nothing containing `Rail 96`
- Saw: found in the widget tree

![F-004](shots/21261-place-all-reuses-empty-rail-fits-1920x1080-04-finding-4.png)

### F-005 S3 `Trim at point` not on screen

Scenario `21262-rails-window-docked-trim-cut` at 960x640. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-unplaced-plate.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Rails and ducts"`
6. `wait 10`
7. `click_text "Add duct"`
8. `wait 10`
9. `shot docked`
10. `expect "Trim at point"`

- Expected: a control or text containing `Trim at point`
- Saw: not found in the widget tree

![F-005](shots/21262-rails-window-docked-trim-cut-960x640-02-finding-5.png)

### F-006 S3 `Cut to length` not on screen

Scenario `21262-rails-window-docked-trim-cut` at 960x640. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-unplaced-plate.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Rails and ducts"`
6. `wait 10`
7. `click_text "Add duct"`
8. `wait 10`
9. `shot docked`
10. `expect "Trim at point"`
11. `expect "Cut to length"`

- Expected: a control or text containing `Cut to length`
- Saw: not found in the widget tree

![F-006](shots/21262-rails-window-docked-trim-cut-960x640-03-finding-6.png)

### F-007 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `21262-rails-window-docked-trim-cut` at 960x640. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-unplaced-plate.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Rails and ducts"`
6. `wait 10`
7. `click_text "Add duct"`
8. `wait 10`
9. `shot docked`
10. `expect "Trim at point"`
11. `expect "Cut to length"`
12. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Plate' over ''; 'Table' over 'Help'

![F-007](shots/21262-rails-window-docked-trim-cut-960x640-04-finding-7.png)

### F-008 S3 step failed: click_text "Cut to length"

Scenario `21262-rails-window-docked-trim-cut` at 960x640. Kind: step.

Steps:

1. `open qa/fixtures/cabinet-unplaced-plate.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Rails and ducts"`
6. `wait 10`
7. `click_text "Add duct"`
8. `wait 10`
9. `shot docked`
10. `expect "Trim at point"`
11. `expect "Cut to length"`
12. `check_layout`
13. `click_text "Cut to length"`

- Expected: the step runs
- Saw: no enabled widget labelled `Cut to length` (match 1)

![F-008](shots/21262-rails-window-docked-trim-cut-960x640-05-finding-8.png)

### F-009 S3 `planning clearance` not on screen

Scenario `21263-plate-shows-wiring-openings-1366` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-wiring-openings.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `shot plate`
6. `move 676 228`
7. `wait 30`
8. `shot hover`
9. `expect "planning clearance"`

- Expected: a control or text containing `planning clearance`
- Saw: not found in the widget tree

![F-009](shots/21263-plate-shows-wiring-openings-1366-1366x768-03-finding-9.png)

### F-010 S3 `planning clearance` not on screen

Scenario `21264-plate-shows-wiring-openings-1920` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-wiring-openings.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `shot plate`
6. `move 1018 264`
7. `wait 30`
8. `shot hover`
9. `expect "planning clearance"`

- Expected: a control or text containing `planning clearance`
- Saw: not found in the widget tree

![F-010](shots/21264-plate-shows-wiring-openings-1920-1920x1080-03-finding-10.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
