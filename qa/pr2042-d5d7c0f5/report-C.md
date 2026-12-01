# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 10 run(s): 10 passed, 0 failed; 3 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796077265 (unix time), source at git d5d7c0f555.

> **WARNING: the program is older than the newest source file by 678 s, it was built before the latest change** The pictures may not show the current code.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Import centre: tiles by purpose, search, detail pane, Import button (727-import-centre) | Layout | 1366x768 | pass | - | 4 |
| Import centre: tiles by purpose, search, detail pane, Import button (727-import-centre) | Layout | 1920x1080 | pass | - | 4 |
| Part tools centre: catalog, assign, describe and clean up as tiles (7373-parts-centre) | Layout | 1366x768 | pass | - | 4 |
| Part tools centre: catalog, assign, describe and clean up as tiles (7373-parts-centre) | Layout | 1920x1080 | pass | - | 4 |
| Parts table import at 700x420: the dialog fits the window and scrolls sideways (9201-parts-table-small-window) | Parts | 1366x768 | pass | - | 1 |
| Parts table import at 700x420: the dialog fits the window and scrolls sideways (9201-parts-table-small-window) | Parts | 1920x1080 | pass | - | 1 |
| Parts: a BMEcat 1.2 file with ETIM codes imports with price, unit and size (701-parts-bmecat-etim-prices) | Parts | 1366x768 | pass | F-001 | 6 |
| Parts: a BMEcat 1.2 file with ETIM codes imports with price, unit and size (701-parts-bmecat-etim-prices) | Parts | 1920x1080 | pass | F-002, F-003 | 7 |
| Assign parts to all devices never gives a drive a power supply (1581-assign-all-never-matches-wrong-kind) | Parts | 1366x768 | pass | - | 2 |
| Assign parts to all devices never gives a drive a power supply (1581-assign-all-never-matches-wrong-kind) | Parts | 1920x1080 | pass | - | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Parts | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/701-parts-bmecat-etim-prices-1366x768-06-finding-1.png |
| F-002 | S4 | Parts | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/701-parts-bmecat-etim-prices-1920x1080-05-finding-2.png |
| F-003 | S4 | Parts | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/701-parts-bmecat-etim-prices-1920x1080-07-finding-3.png |

### F-001 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `701-parts-bmecat-etim-prices` at 1366x768. Kind: layout-maybe.

Steps:

1. `fresh`
2. `key ctrl+k`
3. `text "parts"`
4. `wait 10`
5. `key Return`
6. `wait 20`
7. `shot parts-window`
8. `click_text "More"`
9. `wait 10`
10. `shot more-menu`
11. `expect "No ETIM release installed"`
12. `answer_dialog qa/fixtures/parts/etim-test`
13. `click_text "Install ETIM release (folder)"`
14. `wait 30`
15. `expect "Installed"`
16. `shot etim-installed`
17. `answer_dialog qa/fixtures/parts/bmecat12/example-maker-bmecat-1.2.xml`
18. `click_text "Import catalog files"`
19. `wait 60`
20. `expect "Example Maker"`
21. `expect "no price"`
22. `expect "flags: parts with a warning"`
23. `shot import-report`
24. `check_layout`
25. `click_text "Close"`
26. `wait 10`
27. `click 180 130`
28. `text "EX-1201"`
29. `wait 20`
30. `click 330 227`
31. `wait 20`
32. `expect "42.00 EUR per 100"`
33. `expect "Feed-through terminal 2.5 & marker"`
34. `wait 30`
35. `move 700 400`
36. `wait 30`
37. `shot part-detail`
38. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '3D' over 'Use for selected device'; '3D' over 'Get CAD from TraceParts'

![F-001](shots/701-parts-bmecat-etim-prices-1366x768-06-finding-1.png)

### F-002 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `701-parts-bmecat-etim-prices` at 1920x1080. Kind: layout-maybe.

Steps:

1. `fresh`
2. `key ctrl+k`
3. `text "parts"`
4. `wait 10`
5. `key Return`
6. `wait 20`
7. `shot parts-window`
8. `click_text "More"`
9. `wait 10`
10. `shot more-menu`
11. `expect "No ETIM release installed"`
12. `answer_dialog qa/fixtures/parts/etim-test`
13. `click_text "Install ETIM release (folder)"`
14. `wait 30`
15. `expect "Installed"`
16. `shot etim-installed`
17. `answer_dialog qa/fixtures/parts/bmecat12/example-maker-bmecat-1.2.xml`
18. `click_text "Import catalog files"`
19. `wait 60`
20. `expect "Example Maker"`
21. `expect "no price"`
22. `expect "flags: parts with a warning"`
23. `shot import-report`
24. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '  Browse' over 'Add CAD files…'

![F-002](shots/701-parts-bmecat-etim-prices-1920x1080-05-finding-2.png)

### F-003 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `701-parts-bmecat-etim-prices` at 1920x1080. Kind: layout-maybe.

Steps:

1. `fresh`
2. `key ctrl+k`
3. `text "parts"`
4. `wait 10`
5. `key Return`
6. `wait 20`
7. `shot parts-window`
8. `click_text "More"`
9. `wait 10`
10. `shot more-menu`
11. `expect "No ETIM release installed"`
12. `answer_dialog qa/fixtures/parts/etim-test`
13. `click_text "Install ETIM release (folder)"`
14. `wait 30`
15. `expect "Installed"`
16. `shot etim-installed`
17. `answer_dialog qa/fixtures/parts/bmecat12/example-maker-bmecat-1.2.xml`
18. `click_text "Import catalog files"`
19. `wait 60`
20. `expect "Example Maker"`
21. `expect "no price"`
22. `expect "flags: parts with a warning"`
23. `shot import-report`
24. `check_layout`
25. `click_text "Close"`
26. `wait 10`
27. `click 180 130`
28. `text "EX-1201"`
29. `wait 20`
30. `click 330 227`
31. `wait 20`
32. `expect "42.00 EUR per 100"`
33. `expect "Feed-through terminal 2.5 & marker"`
34. `wait 30`
35. `move 700 400`
36. `wait 30`
37. `shot part-detail`
38. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '  Browse' over 'Add CAD files…'; 'Commissioning' over 'Use for selected device'; 'Commissioning' over 'Get CAD from TraceParts'

![F-003](shots/701-parts-bmecat-etim-prices-1920x1080-07-finding-3.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
