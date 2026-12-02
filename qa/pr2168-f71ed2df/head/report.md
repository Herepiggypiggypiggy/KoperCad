# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 10 run(s): 10 passed, 0 failed; 6 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target2/debug/kopercad`, built 1796185360 (unix time), source at git f71ed2dfbb.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Autopilot: House rules lists every colour class and both smallest-size pickers inside the pane (91080-autopilot-house-rules-fit) | Reports | 1366x768 | pass | F-001 | 2 |
| Autopilot: House rules lists every colour class and both smallest-size pickers inside the pane (91080-autopilot-house-rules-fit) | Reports | 1920x1080 | pass | - | 1 |
| Issues lists a net with two wire numbers, a net with a missing number, and a duplicate number as an error (91081-issues-wire-number-conflicts) | Reports | 1366x768 | pass | - | 1 |
| Issues lists a net with two wire numbers, a net with a missing number, and a duplicate number as an error (91081-issues-wire-number-conflicts) | Reports | 1920x1080 | pass | - | 1 |
| Wire numbering: a long prefix keeps the sample on one line and the Number buttons inside the window (91082-numbering-long-prefix-keeps-buttons) | Schematic | 1366x768 | pass | F-002 | 2 |
| Issues: a list of a thousand rows opens fast and scrolls from the first row to the last (91083-issues-long-list-scrolls) | Schematic | 1366x768 | pass | F-003 | 3 |
| Issues: a list of a thousand rows opens fast and scrolls from the first row to the last (91083-issues-long-list-scrolls) | Schematic | 1920x1080 | pass | F-004 | 3 |
| Issues: a hole pattern the drilling plan leaves out (unreadable entry, 9999 mm hole) is a row (91084-issues-absurd-hole-is-a-row) | Cabinet | 1366x768 | pass | F-005 | 2 |
| Issues: a hole pattern the drilling plan leaves out (unreadable entry, 9999 mm hole) is a row (91084-issues-absurd-hole-is-a-row) | Cabinet | 1920x1080 | pass | F-006 | 2 |
| Wire numbering: a long prefix keeps the sample on one line and the Number buttons inside the window (1920 px) (91085-numbering-long-prefix-keeps-buttons-1920) | Schematic | 1920x1080 | pass | - | 1 |

## Measurements

| Scenario | Step | Result |
|---|---|---|
| 91083-issues-long-list-scrolls @ 1366x768 | frame_stats none 20 | frame_stats none, 20 frames: UI pass 51.6 ms mean, 52.0 median, 67.9 p95, 84.2 worst; whole frame 86.0 mean, 86.6 median, 103.9 p95, 117.3 worst (ms) |
| 91083-issues-long-list-scrolls @ 1920x1080 | frame_stats none 20 | frame_stats none, 20 frames: UI pass 54.6 ms mean, 52.6 median, 78.3 p95, 79.7 worst; whole frame 102.4 mean, 99.6 median, 131.9 p95, 140.4 worst (ms) |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Reports | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/91080-autopilot-house-rules-fit-1366x768-02-finding-1.png |
| F-002 | S4 | Schematic | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/91082-numbering-long-prefix-keeps-buttons-1366x768-02-finding-2.png |
| F-003 | S4 | Schematic | 1366x768 | 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/91083-issues-long-list-scrolls-1366x768-03-finding-3.png |
| F-004 | S4 | Schematic | 1920x1080 | 6 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/91083-issues-long-list-scrolls-1920x1080-03-finding-4.png |
| F-005 | S4 | Cabinet | 1366x768 | 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/91084-issues-absurd-hole-is-a-row-1366x768-02-finding-5.png |
| F-006 | S4 | Cabinet | 1920x1080 | 10 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/91084-issues-absurd-hole-is-a-row-1920x1080-02-finding-6.png |

### F-001 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `91080-autopilot-house-rules-fit` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text Reports`
4. `wait 5`
5. `click_text "Bench output..."`
6. `wait 20`
7. `click_text Autopilot`
8. `wait 20`
9. `click_text "Wire rules"`
10. `wait 4`
11. `click_text "House rules"`
12. `wait 6`
13. `shot house-rules`
14. `expect "Smallest control wire"`
15. `expect "Smallest power wire"`
16. `expect "DC control"`
17. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Warning: Wire size or colour not set' over ''; 'Export bench cut list (PDF)' over 'IEC 60204-1'

![F-001](shots/91080-autopilot-house-rules-fit-1366x768-02-finding-1.png)

### F-002 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `91082-numbering-long-prefix-keeps-buttons` at 1366x768. Kind: layout-maybe.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key ctrl+k`
4. `text "motor starter dol"`
5. `wait 5`
6. `key Enter`
7. `wait 10`
8. `click_text Options`
9. `wait 10`
10. `click_text "Motor starter DOL" Label`
11. `wait 10`
12. `click_text Place Button`
13. `wait 20`
14. `key ctrl+k`
15. `text "wire numbering"`
16. `wait 5`
17. `key Enter`
18. `wait 10`
19. `click_text "Scheme and mode"`
20. `wait 5`
21. `click 1135 176`
22. `text PLANT-NORTH-HALL-LINE-3-WIRE-`
23. `wait 5`
24. `expect "Save scheme only"`
25. `expect_not "LINE-3-WIRE-2"`
26. `shot long-prefix`
27. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '5' over 'Save scheme only'

![F-002](shots/91082-numbering-long-prefix-keeps-buttons-1366x768-02-finding-2.png)

### F-003 S4 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `91083-issues-long-list-scrolls` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/chk-many-issues.kopercad`
2. `wait 30`
3. `click_text "200 errors"`
4. `wait 10`
5. `expect "is used by 3 devices"`
6. `shot first-rows`
7. `frame_stats none 20`
8. `scroll 170 400 -30000`
9. `wait 10`
10. `shot scrolled-to-end`
11. `expect "has no part"`
12. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Help' over '  -K62 has no part'; '200 errors' over '  -K180 has no part'; '600 warnings' over '  -K180 has no part'; '600 infos' over '  -K20 has no part'

![F-003](shots/91083-issues-long-list-scrolls-1366x768-03-finding-3.png)

### F-004 S4 6 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `91083-issues-long-list-scrolls` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/chk-many-issues.kopercad`
2. `wait 30`
3. `click_text "200 errors"`
4. `wait 10`
5. `expect "is used by 3 devices"`
6. `shot first-rows`
7. `frame_stats none 20`
8. `scroll 170 400 -30000`
9. `wait 10`
10. `shot scrolled-to-end`
11. `expect "has no part"`
12. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'File' over '  -K60 has no part'; 'Edit' over '  -K60 has no part'; 'Draw' over '  -K60 has no part'; '200 errors' over '  -K180 has no part'; '600 warnings' over '  -K180 has no part'

![F-004](shots/91083-issues-long-list-scrolls-1920x1080-03-finding-4.png)

### F-005 S4 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `91084-issues-absurd-hole-is-a-row` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/chk-hole-junk.novo`
2. `wait 30`
3. `click_text "8 errors"`
4. `wait 10`
5. `scroll 170 400 -500`
6. `wait 10`
7. `expect "hole dia 9999 mm"`
8. `expect "left out of the drilling plan"`
9. `shot hole-rows`
10. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Duct 97 crosses duct 101 on the plate of...'; '8 errors' over 'Duct 98 crosses duct 101 on the plate of...'; '9 warnings' over 'Duct 98 crosses duct 101 on the plate of...'; '3 infos' over 'Duct 98 crosses duct 101 on the plate of...'

![F-005](shots/91084-issues-absurd-hole-is-a-row-1366x768-02-finding-5.png)

### F-006 S4 10 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `91084-issues-absurd-hole-is-a-row` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/chk-hole-junk.novo`
2. `wait 30`
3. `click_text "8 errors"`
4. `wait 10`
5. `scroll 170 400 -500`
6. `wait 10`
7. `expect "hole dia 9999 mm"`
8. `expect "left out of the drilling plan"`
9. `shot hole-rows`
10. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'File' over 'Duct 98 crosses duct 101 on the plate of...'; 'Edit' over 'Duct 98 crosses duct 101 on the plate of...'; 'Draw' over 'Duct 98 crosses duct 101 on the plate of...'; 'View' over 'Duct 98 crosses duct 101 on the plate of...'; 'Check' over 'Duct 98 crosses duct 101 on the plate of...'

![F-006](shots/91084-issues-absurd-hole-is-a-row-1920x1080-02-finding-6.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
