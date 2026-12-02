# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 4 passed, 0 failed; 2 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/pr-bin/kopercad`, built 1796208575 (unix time), source at git a10550b35f.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Company macro shows a read-only label, Rename, Move and Edit parameters are off, Copy to my macros is in view (21290-company-macro-is-read-only) | Windows | 1366x768 | pass | - | 1 |
| Company macro shows a read-only label, Rename, Move and Edit parameters are off, Copy to my macros is in view (21290-company-macro-is-read-only) | Windows | 1920x1080 | pass | - | 1 |
| Macros window says a placed macro is not in your library after its file is deleted (21291-macros-window-says-placed-macro-source-is-gone) | Windows | 1366x768 | pass | F-001 | 2 |
| Macros window says a placed macro is not in your library after its file is deleted (21291-macros-window-says-placed-macro-source-is-gone) | Windows | 1920x1080 | pass | F-002 | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Windows | 1366x768 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/21291-macros-window-says-placed-macro-source-is-gone-1366x768-02-finding-1.png |
| F-002 | S4 | Windows | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/21291-macros-window-says-placed-macro-source-is-gone-1920x1080-02-finding-2.png |

### F-001 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `21291-macros-window-says-placed-macro-source-is-gone` at 1366x768. Kind: layout-maybe.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key ctrl+k`
4. `text "place macro"`
5. `wait 5`
6. `key Enter`
7. `wait 10`
8. `click_text "Maintenance socket with RCBO" Label`
9. `wait 10`
10. `click_text Place Button`
11. `wait 20`
12. `expect "Placed Maintenance socket with RCBO"`
13. `key ctrl+k`
14. `wait 4`
15. `text macros`
16. `wait 6`
17. `key Enter`
18. `wait 30`
19. `click_text "Maintenance socket with RCBO  (9)"`
20. `wait 6`
21. `click_text "Delete" Button`
22. `wait 10`
23. `shot source-gone`
24. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Pump feeder frequency controlled  (24)' over 'Import...'; 'Pump feeder frequency controlled  (24)' over 'Export pack...'; 'Pump feeder frequency controlled  (24)' over 'Trash (1)'

![F-001](shots/21291-macros-window-says-placed-macro-source-is-gone-1366x768-02-finding-1.png)

### F-002 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `21291-macros-window-says-placed-macro-source-is-gone` at 1920x1080. Kind: layout-maybe.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key ctrl+k`
4. `text "place macro"`
5. `wait 5`
6. `key Enter`
7. `wait 10`
8. `click_text "Maintenance socket with RCBO" Label`
9. `wait 10`
10. `click_text Place Button`
11. `wait 20`
12. `expect "Placed Maintenance socket with RCBO"`
13. `key ctrl+k`
14. `wait 4`
15. `text macros`
16. `wait 6`
17. `key Enter`
18. `wait 30`
19. `click_text "Maintenance socket with RCBO  (9)"`
20. `wait 6`
21. `click_text "Delete" Button`
22. `wait 10`
23. `shot source-gone`
24. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Hoist drive with encoder speed feedback ...' over 'Import...'; 'Hoist drive with encoder speed feedback ...' over 'Export pack...'; 'Hoist drive with encoder speed feedback ...' over 'Trash (1)'

![F-002](shots/21291-macros-window-says-placed-macro-source-is-gone-1920x1080-02-finding-2.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
