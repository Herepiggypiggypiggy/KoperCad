# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 13 run(s): 13 passed, 0 failed; 2 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target-shared/debug/kopercad`, built 1796135628 (unix time), source at git 35b0f056ae.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| The Placed ... line stays on the bar when the parts card appears (20103-macro-placed-line-stays-with-parts-card) | Schematic | 1366x768 | pass | - | 1 |
| The Placed ... line stays on the bar when the parts card appears (20103-macro-placed-line-stays-with-parts-card) | Schematic | 1920x1080 | pass | - | 1 |
| Place macro shows what to connect, in the open (20106-place-macro-shows-what-to-connect) | Macros | 1366x768 | pass | - | 1 |
| Place macro shows what to connect, in the open (20106-place-macro-shows-what-to-connect) | Macros | 1920x1080 | pass | - | 1 |
| Undo takes the devices without a part card away (20107-undo-takes-the-parts-card-away) | Macros | 1366x768 | pass | - | 2 |
| Undo takes the devices without a part card away (20107-undo-takes-the-parts-card-away) | Macros | 1920x1080 | pass | - | 2 |
| Cabinet: a length typed with a decimal comma works in the Rails and ducts cells (20108-rails-cell-takes-decimal-comma) | Cabinet | 1366x768 | pass | F-001 | 3 |
| Cabinet: the cut list never reads -0 mm scrap (20109-cut-list-scrap-reads-zero) | Cabinet | 1366x768 | pass | - | 1 |
| Cabinet: a length typed with a decimal comma works in the Rails and ducts cells (20110-rails-cell-takes-decimal-comma-1920) | Cabinet | 1920x1080 | pass | F-002 | 3 |
| Cabinet: the cut list never reads -0 mm scrap (20111-cut-list-scrap-reads-zero-1920) | Cabinet | 1920x1080 | pass | - | 1 |
| Place macro from a generated page: it lands on the first drawing page, not on the contents table (223-macro-on-generated-page-goes-to-drawing) | Schematic | 1366x768 | pass | - | 4 |
| Three-phase supply is fed when placed after the starter (310-supply-macro-feeds-live) | Live | 1366x768 | pass | - | 4 |
| Three-phase supply is fed when placed after the starter (310-supply-macro-feeds-live) | Live | 1920x1080 | pass | - | 4 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Cabinet | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20108-rails-cell-takes-decimal-comma-1366x768-03-finding-1.png |
| F-002 | S4 | Cabinet | 1920x1080 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20110-rails-cell-takes-decimal-comma-1920-1920x1080-03-finding-2.png |

### F-001 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20108-rails-cell-takes-decimal-comma` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-lesson-t-junctions.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Rails and ducts"`
6. `wait 10`
7. `click 1321 72`
8. `wait 10`
9. `shot before`
10. `click_text "25 mm" #1`
11. `wait 6`
12. `key ctrl+a`
13. `text 30,5`
14. `key Return`
15. `wait 12`
16. `shot after`
17. `expect "30.5 mm"`
18. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cabinet' over 'Close window'; '+CAB' over 'Lesson: Rails and wiring ducts'; '  Rules' over 'Add duct'; '  Plate setup' over 'Add vertical duct'; '  Size enclosure' over 'Centre rails on devices'

![F-001](shots/20108-rails-cell-takes-decimal-comma-1366x768-03-finding-1.png)

### F-002 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20110-rails-cell-takes-decimal-comma-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-lesson-t-junctions.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Rails and ducts"`
6. `wait 10`
7. `click 1875 72`
8. `wait 10`
9. `shot before`
10. `click_text "25 mm" #1`
11. `wait 6`
12. `key ctrl+a`
13. `text 30,5`
14. `key Return`
15. `wait 12`
16. `shot after`
17. `expect "30.5 mm"`
18. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Reports' over 'Close window'; ' New' over 'Lesson: Rails and wiring ducts'; 'File them' over 'Rail 94'; '+CAB' over 'Add duct'; '  Rules' over 'Centre rails on devices'

![F-002](shots/20110-rails-cell-takes-decimal-comma-1920-1920x1080-03-finding-2.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
