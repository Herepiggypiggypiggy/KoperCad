# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 28 run(s): 27 passed, 1 failed; 8 finding(s) (1 blocking, S1 to S3).

Program: `/home/user/target-shared/debug/kopercad`, built 1796131054 (unix time), source at git ce22313413.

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
| Cabinet: a length typed with a decimal comma works in the Rails and ducts cells (20108-rails-cell-takes-decimal-comma-1920) | Cabinet | 1920x1080 | pass | F-001 | 3 |
| Cabinet: a length typed with a decimal comma works in the Rails and ducts cells (20108-rails-cell-takes-decimal-comma) | Cabinet | 1366x768 | pass | F-002 | 3 |
| Cabinet: the cut list never reads -0 mm scrap (20109-cut-list-scrap-reads-zero-1920) | Cabinet | 1920x1080 | pass | - | 1 |
| Cabinet: the cut list never reads -0 mm scrap (20109-cut-list-scrap-reads-zero) | Cabinet | 1366x768 | pass | - | 1 |
| Place macro from a generated page: it lands on the first drawing page, not on the contents table (223-macro-on-generated-page-goes-to-drawing) | Schematic | 1366x768 | pass | - | 4 |
| Place macro from a generated page, wide window: it lands on the first drawing page (224-macro-on-generated-page-1920) | Schematic | 1920x1080 | pass | - | 3 |
| Three-phase supply is fed when placed after the starter (310-supply-macro-feeds-live) | Live | 1366x768 | pass | - | 4 |
| Three-phase supply is fed when placed after the starter (310-supply-macro-feeds-live) | Live | 1920x1080 | pass | - | 4 |
| A placed circuit lands in the visible part of a drawn page (792-circuit-lands-in-view) | Schematic | 1366x768 | pass | - | 1 |
| A placed circuit lands in the visible part of a drawn page (792-circuit-lands-in-view) | Schematic | 1920x1080 | pass | - | 1 |
| A placed circuit lands where the pointer was on the drawing (797-circuit-lands-at-the-pointer) | Schematic | 1366x768 | pass | - | 2 |
| A placed circuit lands where the pointer was on the drawing, large window (797b-circuit-lands-at-the-pointer-1920) | Schematic | 1920x1080 | pass | - | 2 |
| Place macro: the PLC input card says it is symbols only and where to get a card (99-plc-macro-points-to-card) | Schematic | 1366x768 | pass | - | 2 |
| Place macro: the PLC input card says it is symbols only and where to get a card (1920x1080) (99b-plc-macro-points-to-card-1920) | Schematic | 1920x1080 | pass | - | 2 |
| Live view: Why? on a coil whose return wire is missing names the other side of the supply (1612-live-why-open-coil-return-1920) | Schematic | 1920x1080 | fail | F-003 | 3 |
| Cabinet: Rails and ducts refuses a duct turn that would lie over another duct (1612-rails-list-refuses-duct-overlap-1920) | Cabinet | 1920x1080 | pass | F-004 | 3 |
| Cabinet: Rails and ducts refuses a duct turn that would lie over another duct (1612-rails-list-refuses-duct-overlap) | Cabinet | 1366x768 | pass | F-005 | 3 |
| About names the graphics adapters a stopped start made KoperCAD try last (1590-about-names-graphics-tried-last) | Start | 1366x768 | pass | - | 1 |
| About names the graphics adapters a stopped start made KoperCAD try last (1590-about-names-graphics-tried-last) | Start | 1920x1080 | pass | - | 1 |
| Controller gamepad: a (fake) pad drives the radio hoist, the dead-man gates it, unplugging stops it (1590-controller-gamepad) | Live | 1366x768 | pass | F-006 | 8 |
| Cabinet: drag a duct's end handle shorter, then cut it to a stock length (1920x1080) (1590-duct-ends-trim-1920) | Cabinet | 1920x1080 | pass | F-007 | 6 |
| Cabinet: drag a duct's end handle shorter, then cut it to a stock length (1366x768) (1590-duct-ends-trim) | Cabinet | 1366x768 | pass | F-008 | 6 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Cabinet | 1920x1080 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20108-rails-cell-takes-decimal-comma-1920-1920x1080-03-finding-1.png |
| F-002 | S4 | Cabinet | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20108-rails-cell-takes-decimal-comma-1366x768-03-finding-2.png |
| F-003 | S3 | Schematic | 1920x1080 | `to the other side of the supply` not on screen | shots/1612-live-why-open-coil-return-1920-1920x1080-02-finding-3.png |
| F-004 | S4 | Cabinet | 1920x1080 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1612-rails-list-refuses-duct-overlap-1920-1920x1080-03-finding-4.png |
| F-005 | S4 | Cabinet | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1612-rails-list-refuses-duct-overlap-1366x768-03-finding-5.png |
| F-006 | S4 | Live | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1590-controller-gamepad-1366x768-03-finding-6.png |
| F-007 | S4 | Cabinet | 1920x1080 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1590-duct-ends-trim-1920-1920x1080-04-finding-7.png |
| F-008 | S4 | Cabinet | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1590-duct-ends-trim-1366x768-04-finding-8.png |

### F-001 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20108-rails-cell-takes-decimal-comma-1920` at 1920x1080. Kind: layout-maybe.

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

![F-001](shots/20108-rails-cell-takes-decimal-comma-1920-1920x1080-03-finding-1.png)

### F-002 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-002](shots/20108-rails-cell-takes-decimal-comma-1366x768-03-finding-2.png)

### F-003 S3 `to the other side of the supply` not on screen

Scenario `1612-live-why-open-coil-return-1920` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/coil-open-return.novo`
2. `wait 30`
3. `key shift+l`
4. `wait 20`
5. `try click_text "Go to page 2 Control circuit"`
6. `wait 20`
7. `shot live-control-page`
8. `click_text "Why?"`
9. `wait 10`
10. `click 560 632`
11. `wait 10`
12. `expect "to the other side of the supply"`

- Expected: a control or text containing `to the other side of the supply`
- Saw: not found in the widget tree

![F-003](shots/1612-live-why-open-coil-return-1920-1920x1080-02-finding-3.png)

### F-004 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1612-rails-list-refuses-duct-overlap-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-lesson-t-junctions.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Rails and ducts"`
6. `wait 10`
7. `click 1875 72`
8. `wait 10`
9. `shot list`
10. `click_text "Turn" #6`
11. `wait 10`
12. `expect "A duct cannot lie over"`
13. `shot refused`
14. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Reports' over 'Close window'; ' New' over 'Lesson: Rails and wiring ducts'; 'File them' over 'Rail 94'; '+CAB' over 'Add duct'; '  Rules' over 'Centre rails on devices'

![F-004](shots/1612-rails-list-refuses-duct-overlap-1920-1920x1080-03-finding-4.png)

### F-005 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1612-rails-list-refuses-duct-overlap` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-lesson-t-junctions.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Rails and ducts"`
6. `wait 10`
7. `click 1321 72`
8. `wait 10`
9. `shot list`
10. `click_text "Turn" #6`
11. `wait 10`
12. `expect "A duct cannot lie over"`
13. `shot refused`
14. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cabinet' over 'Close window'; '+CAB' over 'Lesson: Rails and wiring ducts'; '  Rules' over 'Add duct'; '  Plate setup' over 'Add vertical duct'; '  Size enclosure' over 'Centre rails on devices'

![F-005](shots/1612-rails-list-refuses-duct-overlap-1366x768-03-finding-5.png)

### F-006 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1590-controller-gamepad` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/radio-hoist.novo`
2. `wait 20`
3. `key shift+l`
4. `wait 20`
5. `click_text "Controller…"`
6. `wait 20`
7. `scroll 1180 500 -700`
8. `wait 10`
9. `click_text "Gamepad"`
10. `wait 20`
11. `scroll 1180 500 -100`
12. `wait 10`
13. `expect "Test gamepad (fake)"`
14. `expect "Connected"`
15. `expect "This controller has no pad map yet."`
16. `shot section-no-map`
17. `click_text "Edit map…"`
18. `wait 20`
19. `expect "Which axis or button of the pad"`
20. `click_text "Suggest a map"`
21. `wait 20`
22. `shot map-editor`
23. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Schematic' over 'Sticky'; 'Cabinet' over 'Reset'

![F-006](shots/1590-controller-gamepad-1366x768-03-finding-6.png)

### F-007 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1590-duct-ends-trim-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-lesson.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `key ctrl+k`
6. `wait 3`
7. `text rails and ducts`
8. `wait 4`
9. `key Enter`
10. `wait 10`
11. `click 1875 72`
12. `wait 10`
13. `click_text "Add duct"`
14. `wait 10`
15. `expect "Cut from one 2000 mm bar"`
16. `expect "Trim at point"`
17. `shot card`
18. `mouse_down 1499 1008`
19. `move 1439 1008`
20. `move 1379 1008`
21. `wait 5`
22. `shot dragging`
23. `mouse_up 1379 1008`
24. `wait 10`
25. `expect "Cut from one 2000 mm bar"`
26. `shot shortened`
27. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Reports' over 'Close window'; ' New' over 'Lesson: Rails and wiring ducts'; 'File them' over 'Rail 91'; '+CAB' over 'Add duct'; '  Rules' over 'Centre rails on devices'

![F-007](shots/1590-duct-ends-trim-1920-1920x1080-04-finding-7.png)

### F-008 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1590-duct-ends-trim` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-lesson.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `key ctrl+k`
6. `wait 3`
7. `text rails and ducts`
8. `wait 4`
9. `key Enter`
10. `wait 10`
11. `click 1321 72`
12. `wait 10`
13. `click_text "Add duct"`
14. `wait 10`
15. `expect "Cut from one 2000 mm bar"`
16. `expect "Trim at point"`
17. `shot card`
18. `mouse_down 985 705`
19. `move 925 705`
20. `move 865 705`
21. `wait 5`
22. `shot dragging`
23. `mouse_up 865 705`
24. `wait 10`
25. `expect "Cut from one 2000 mm bar"`
26. `shot shortened`
27. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cabinet' over 'Close window'; '+CAB' over 'Lesson: Rails and wiring ducts'; '  Rules' over 'Add duct'; '  Plate setup' over 'Add vertical duct'; '  Size enclosure' over 'Centre rails on devices'

![F-008](shots/1590-duct-ends-trim-1366x768-04-finding-8.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
