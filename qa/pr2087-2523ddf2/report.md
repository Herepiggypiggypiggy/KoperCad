# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 6 run(s): 6 passed, 0 failed; 2 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target-shared/debug/kopercad`, built 1796126381 (unix time), source at git 2523ddf25d.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| The Placed ... line stays on the bar when the parts card appears (20103-macro-placed-line-stays-with-parts-card) | Schematic | 1366x768 | pass | - | 1 |
| The Placed ... line stays on the bar when the parts card appears (20103-macro-placed-line-stays-with-parts-card) | Schematic | 1920x1080 | pass | - | 1 |
| Opening Plate setup does not edit the project (20104-plate-setup-opens-without-editing) | Cabinet | 1366x768 | pass | - | 1 |
| Opening Plate setup does not edit the project (20104-plate-setup-opens-without-editing) | Cabinet | 1920x1080 | pass | - | 1 |
| Macro editor refuses a duplicate name on screen; Macros window fits; Save as macro name has focus (20105-macro-guards-and-short-macros-window) | Macros | 1366x768 | pass | F-001 | 5 |
| Macro editor refuses a duplicate name on screen; Macros window fits; Save as macro name has focus (20105-macro-guards-and-short-macros-window) | Macros | 1920x1080 | pass | F-002 | 5 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Macros | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20105-macro-guards-and-short-macros-window-1366x768-02-finding-1.png |
| F-002 | S4 | Macros | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20105-macro-guards-and-short-macros-window-1920x1080-02-finding-2.png |

### F-001 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20105-macro-guards-and-short-macros-window` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text macros window`
5. `wait 8`
6. `key Enter`
7. `wait 20`
8. `click_text "Maintenance socket with RCBO"`
9. `wait 12`
10. `shot macros-selected`
11. `expect_enabled "Place"`
12. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Hoist load limit with latching relay  (5...' over 'Rename'; 'Hoist load limit with latching relay  (5...' over 'Move to...'; 'Hoist load limit with latching relay  (5...' over 'Export...'; 'Hoist two-speed with rectifier brake  (1...' over 'Import...'; 'Hoist two-speed with rectifier brake  (1...' over 'Export pack...'

![F-001](shots/20105-macro-guards-and-short-macros-window-1366x768-02-finding-1.png)

### F-002 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20105-macro-guards-and-short-macros-window` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text macros window`
5. `wait 8`
6. `key Enter`
7. `wait 20`
8. `click_text "Maintenance socket with RCBO"`
9. `wait 12`
10. `shot macros-selected`
11. `expect_enabled "Place"`
12. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Bridge travel two motors on one drive  (...' over 'Rename'; 'Bridge travel two motors on one drive  (...' over 'Move to...'; 'Bridge travel two motors on one drive  (...' over 'Export...'

![F-002](shots/20105-macro-guards-and-short-macros-window-1920x1080-02-finding-2.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
