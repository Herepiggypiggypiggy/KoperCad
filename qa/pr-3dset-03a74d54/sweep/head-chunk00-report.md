# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 100 run(s): 88 passed, 12 failed; 40 finding(s) (14 blocking, S1 to S3).

Program: `/home/user/target-shared/debug/kopercad`, built 1796100644 (unix time), source at git 65dda09471.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Every workspace of the example (02-workspaces) | Workspaces | 1366x768 | pass | - | 9 |
| Every workspace of the example (02-workspaces) | Workspaces | 1920x1080 | pass | - | 9 |
| Command search (Ctrl+K) (04-command-search) | Search | 1366x768 | pass | - | 2 |
| Command search (Ctrl+K) (04-command-search) | Search | 1920x1080 | pass | - | 2 |
| Light look: every workspace and the main dialogs (10-light-look) | Layout | 1366x768 | pass | - | 8 |
| Light look: every workspace and the main dialogs (10-light-look) | Layout | 1920x1080 | pass | - | 8 |
| 3D Heat vents: the Cooling selection proposes a fan and the Vents panel adds it (110-3d-heat-vents-cooling) | 3D | 1280x688 | pass | F-001, F-002, F-003 | 6 |
| 3D Heat vents: the Cooling selection proposes a fan and the Vents panel adds it (110-3d-heat-vents-cooling) | 3D | 1366x768 | pass | F-004, F-005 | 5 |
| 3D Heat vents: the Cooling selection proposes a fan and the Vents panel adds it (110-3d-heat-vents-cooling) | 3D | 1920x1080 | pass | - | 3 |
| Dialogs are windows: Preferences opens on screen, moves by its title bar and resizes (1101-dialogs-move-and-resize) | Windows | 1366x768 | pass | - | 3 |
| Dialogs are windows at 1920x1080: Preferences moves by its title bar and resizes (1101b-dialogs-move-and-resize-1920) | Windows | 1920x1080 | pass | - | 4 |
| Windows at 1366x768: dragged to the screen edge, resized to the minimum, Reset panel layout recovers them, the dock stays on screen (1103-windows-edges-1366) | Windows | 1366x768 | pass | - | 8 |
| Windows at 1920x1080: dragged to the screen edge, resized to the minimum, Reset panel layout recovers them, the dock stays on screen (1104-windows-edges-1920) | Windows | 1920x1080 | pass | - | 8 |
| 3D Heat vents (1920): the row under the pointer marks its opening (111-3d-heat-vents-hover-1920) | 3D | 1920x1080 | fail | F-006 | 1 |
| Double click on a title bar maximises a window and a second one restores it (Pages flyout, Preferences) (1110-maximise-by-double-click) | Windows | 1366x768 | pass | - | 6 |
| Double click on a title bar maximises a window and a second one restores it (Preferences, 1920x1080) (1111-maximise-by-double-click-1920) | Windows | 1920x1080 | pass | - | 3 |
| 3D Heat: the status line sits on its own row, and the Cooling advice window shows its notes once (112-3d-heat-panel-row-and-advice) | 3D | 1280x688 | pass | F-007 | 4 |
| 3D Heat: the status line sits on its own row, and the Cooling advice window shows its notes once (112-3d-heat-panel-row-and-advice) | 3D | 1366x768 | pass | - | 3 |
| 3D Heat: the status line sits on its own row, and the Cooling advice window shows its notes once (112-3d-heat-panel-row-and-advice) | 3D | 1920x1080 | pass | - | 3 |
| A settings form (Preferences) opens docked in the right strip, folds, and its close button cancels (1366x768) (1142-form-docks-right-and-cancels) | Windows | 1366x768 | pass | - | 3 |
| A settings form (Preferences) opens docked in the right strip, folds, and its close button cancels (1920x1080) (1143-form-docks-right-and-cancels-1920) | Windows | 1920x1080 | pass | - | 3 |
| Ask Claude plan and change set cards in the light look (13-ask-claude-light) | Assistant | 1366x768 | pass | - | 3 |
| Journey: example project to placed, routed and cut-listed cabinet (13-journey-cabinet) | Journeys | 1366x768 | pass | - | 8 |
| Journey: example project to placed, routed and cut-listed cabinet (13-journey-cabinet) | Journeys | 1920x1080 | pass | - | 8 |
| 3D Heat panel: Cooler layout takes you to the Cabinet view with the search (135-3d-cooler-layout-button) | Heat | 1366x768 | fail | F-008 | 5 |
| 3D Heat panel: Cooler layout takes you to the Cabinet view with the search (135b-3d-cooler-layout-button-1920) | Heat | 1920x1080 | fail | F-009 | 5 |
| (1920) Ask Claude plan and change set cards in the light look (13b-ask-claude-light-1920) | Assistant | 1920x1080 | pass | - | 3 |
| PLC panel lesson: each step with the lesson card open, done with the keys the card names (150-plc-panel-lesson) | Cabinet | 1366x768 | pass | F-010 | 11 |
| PLC panel lesson: each step with the lesson card open, done with the keys the card names (150-plc-panel-lesson) | Cabinet | 1920x1080 | pass | - | 10 |
| 3D view: EMC view with the magnetic field estimate on the plate (151-emc-field-3d) | 3D | 1366x768 | fail | F-011 | 3 |
| 3D view: EMC view with the magnetic field estimate on the plate (151-emc-field-3d) | 3D | 1920x1080 | fail | F-012 | 3 |
| Schematic: EMC net classes (wire colours, tags, legend, wire card, set class), dark and light (154-emc-net-classes-schematic) | Schematic | 1366x768 | pass | - | 6 |
| Schematic (1920x1080): EMC net classes (wire colours, tags, legend, wire card, set class), dark and light (155-emc-net-classes-schematic-1920) | Schematic | 1920x1080 | pass | - | 6 |
| 3D: heat and EMC switch off from the toolbar and stay off, one switch each (1599-3d-panels-audit) | 3D | 1366x768 | pass | - | 8 |
| 3D: heat and EMC switch off from the toolbar and stay off, one switch each (1599-3d-panels-audit) | 3D | 1920x1080 | pass | - | 8 |
| 3D vents, final walk: hot run, the proposal card, add by card, save under a new name, reopen, run again (160-3d-vents-final-walk) | 3D | 1280x688 | pass | F-013, F-014, F-015, F-016 | 12 |
| 3D vents, final walk: hot run, the proposal card, add by card, save under a new name, reopen, run again (160-3d-vents-final-walk) | 3D | 1366x768 | pass | F-017, F-018, F-019 | 11 |
| 3D vents, final walk: hot run, the proposal card, add by card, save under a new name, reopen, run again (160-3d-vents-final-walk) | 3D | 1920x1080 | pass | - | 8 |
| Heat: Cancel on a running simulation stops it and the Simulate button comes back (1601-heat-cancel-stops-and-gives-the-button-back) | 3D | 1366x768 | pass | - | 2 |
| Heat: Cancel on a running simulation stops it and the Simulate button comes back (1601-heat-cancel-stops-and-gives-the-button-back) | 3D | 1920x1080 | pass | - | 2 |
| 3D Heat: the cloud is visible at its default and the slice shows device cuts, not holes (1602-3d-heat-cloud-and-slice-solids) | 3D | 1366x768 | pass | - | 3 |
| 3D Heat: the cloud is visible at its default and the slice shows device cuts, not holes (1602-3d-heat-cloud-and-slice-solids) | 3D | 1920x1080 | fail | F-020 | 1 |
| 3D vents card with the Cooling what-if window open: the Heat window does not cover the card's buttons (1604-3d-vents-beside-whatif) | 3D | 1280x688 | pass | F-021, F-022 | 4 |
| 3D vents card with the Cooling what-if window open: the Heat window does not cover the card's buttons (1604-3d-vents-beside-whatif) | 3D | 1366x768 | pass | F-023 | 3 |
| 3D vents card with the Cooling what-if window open: the Heat window does not cover the card's buttons (1604-3d-vents-beside-whatif) | 3D | 1920x1080 | pass | F-024, F-025 | 4 |
| 3D view: EMC Bonding layer on a painted plate, close-up of the drive at 1366x768 (weak bond outline, drive height) (161-emc-bonding-3d-1366) | 3D | 1366x768 | pass | - | 3 |
| New cabinet window: Ctrl+K opens command search instead of typing into the name (16180-new-cabinet-window-ctrl-k-opens-command-search) | Hostile | 1366x768 | pass | - | 2 |
| New cabinet window: Ctrl+K opens command search instead of typing into the name (16180-new-cabinet-window-ctrl-k-opens-command-search) | Hostile | 1920x1080 | pass | - | 2 |
| 3D view: EMC Bonding layer on a painted plate, close-up of the drive at 1920x1080 (weak bond outline, drive height) (162-emc-bonding-3d-1920) | 3D | 1920x1080 | pass | - | 3 |
| Cabinet plate: EMC Bonding layer on a painted plate (weak bond outline, legend) (163-emc-bonding-plate) | Cabinet | 1366x768 | pass | - | 4 |
| 3D heat: one Flow control, a calm default, a speed key in m/s and the through-flow verdict (1630-3d-flow-control) | 3D | 1366x768 | pass | F-026, F-027 | 6 |
| 3D heat: one Flow control, a calm default, a speed key in m/s and the through-flow verdict (1630-3d-flow-control) | 3D | 1920x1080 | pass | - | 4 |
| Status chip: the heat run is in sight in 3D and the Cabinet, with every panel closed (1631-sim-status-chip) | 3D | 1366x768 | pass | - | 5 |
| Status chip: the heat run is in sight in 3D and the Cabinet, with every panel closed (1631-sim-status-chip) | 3D | 1920x1080 | pass | - | 5 |
| Cabinet plate (1920x1080): EMC Bonding layer on a painted plate (weak bond outline, legend) (164-emc-bonding-plate-1920) | Cabinet | 1920x1080 | pass | - | 4 |
| 3D heat: the Heat flow layer has a W/m2 key and the through-flow line says how many watts the air carries out (1641-3d-heat-flux-legend) | 3D | 1366x768 | pass | F-028 | 3 |
| 3D heat: the Heat flow layer has a W/m2 key and the through-flow line says how many watts the air carries out (1641-3d-heat-flux-legend) | 3D | 1920x1080 | pass | - | 2 |
| Cabinet plate: EMC Shields and Bonding layers (all round, pigtail, not connected rings; good bond outline) (165-emc-shields-plate) | Cabinet | 1366x768 | pass | - | 6 |
| Cabinet plate (1920x1080): EMC Shields and Bonding layers (all round, pigtail, not connected rings; good bond outline) (166-emc-shields-plate-1920) | Cabinet | 1920x1080 | pass | - | 6 |
| Place palette: the circuit chapters are lines of their own (17102-circuit-chapters-in-place-palette) | Schematic | 1366x768 | pass | - | 1 |
| Place palette: the circuit chapters are lines of their own (17102-circuit-chapters-in-place-palette) | Schematic | 1920x1080 | pass | - | 1 |
| 3D rail: Layers and Hide flyouts, 3D view pane, Section controls (18080-3d-layers-rail) | Layout | 1366x768 | pass | - | 5 |
| 3D rail: Layers and Hide flyouts, slim strip, Section controls (18080b-3d-layers-rail-1920) | Layout | 1920x1080 | pass | - | 5 |
| 3D Heat: the cloud keeps its density from every angle and 100 C+ air is white-hot (1810-3d-heat-cloud-same-from-every-angle) | 3D | 1366x768 | fail | F-029 | 5 |
| 3D Heat: the cloud keeps its density from every angle and 100 C+ air is white-hot (1810-3d-heat-cloud-same-from-every-angle) | 3D | 1920x1080 | fail | F-030, F-031 | 6 |
| Simulation status is a status bar slot in Cabinet and 3D, no floating chip (18110-status-bar-heat-chip) | Heat | 1366x768 | pass | - | 7 |
| Simulation status is a status bar slot in Cabinet and 3D, no floating chip (18110-status-bar-heat-chip) | Heat | 1920x1080 | pass | - | 7 |
| 3D and Cabinet have no floating chips: the 3D view pane and the tool strips are docked panes (18120-3d-no-floating-chips) | 3D | 1366x768 | pass | - | 6 |
| 3D and Cabinet have no floating chips: the 3D view pane and the tool strips are docked panes (18120-3d-no-floating-chips) | 3D | 1920x1080 | pass | - | 6 |
| Under 1100 wide the 3D view pane stays floating at the top left and clears the view cube (18121-3d-view-pane-narrow-window) | 3D | 1024x768 | pass | - | 2 |
| 3D Heat vents: air in and air out balance (solver fluxes) with a fan and a grille (1814-3d-vents-air-in-equals-air-out) | 3D | 1366x768 | pass | F-032 | 4 |
| 3D Heat vents: air in and air out balance (solver fluxes) with a fan and a grille (1814-3d-vents-air-in-equals-air-out) | 3D | 1920x1080 | fail | F-033 | 1 |
| 3D Heat vents: before any run the openings show no measured flow and the panel says why (1815-3d-vents-no-run-wording) | 3D | 1366x768 | pass | - | 2 |
| 3D Heat vents: before any run the openings show no measured flow and the panel says why (1815-3d-vents-no-run-wording) | 3D | 1920x1080 | pass | - | 2 |
| 3D Heat: Heat flow modes, device paths and the cloud that moves with the air (18150-3d-heat-flow-modes-and-moving-cloud) | 3D | 1366x768 | pass | - | 3 |
| 3D Heat: Heat flow modes, device paths and the cloud that moves with the air (18150-3d-heat-flow-modes-and-moving-cloud) | 3D | 1920x1080 | pass | - | 3 |
| 3D Heat: Heat flow lines have their own Lines (number) and Intensity sliders (18151-3d-heat-flow-lines-number-and-intensity) | 3D | 1366x768 | pass | - | 1 |
| 3D Heat: Heat flow lines have their own Lines (number) and Intensity sliders (18151-3d-heat-flow-lines-number-and-intensity) | 3D | 1920x1080 | pass | - | 1 |
| Work cards: the Build order strip prints the workshop pack (183-workpack-from-build-order) | 3D | 1366x768 | pass | - | 2 |
| Work cards: the Build order strip prints the workshop pack (183-workpack-from-build-order) | 3D | 1920x1080 | pass | - | 2 |
| Work cards: Bench output button, light theme (185-workpack-bench-output-light) | Reports | 1366x768 | pass | - | 2 |
| Work cards: Bench output button, light theme (185-workpack-bench-output-light) | Reports | 1920x1080 | pass | - | 2 |
| 3D Heat: add a fan inside the cabinet, the Fans inside section shows the row and the model label (1860-3d-fans-inside) | 3D | 1366x768 | pass | - | 2 |
| 3D Heat: door seal leaks and a dusty filter mat on a grille (1860-heat-door-seal-filter-mat) | 3D | 1920x1080 | fail | F-034 | 4 |
| 3D Heat: add a fan inside the cabinet, the Fans inside section shows the row and the model label (1860b-3d-fans-inside-1920) | 3D | 1920x1080 | pass | - | 2 |
| 3D Heat: door seal row and filter rows are reachable in a narrow window (1861-heat-door-seal-narrow-window) | 3D | 1366x768 | pass | F-035 | 3 |
| 3D Heat strip and line plot show the short (estimate) tag for a catalogue enclosure (1866-heat-estimate-tag) | 3D | 1366x768 | pass | F-036 | 2 |
| 3D Heat: pinned probes, plot along a line and air volume numbers (1866-heat-probes-line-numbers-1920) | 3D | 1920x1080 | fail | F-037, F-038 | 5 |
| 3D Heat: pinned probes, plot along a line and air volume numbers (1866-heat-probes-line-numbers) | 3D | 1366x768 | fail | F-039, F-040 | 2 |
| Place palette: a symbol just placed leads the empty field under Recent (186712-place-palette-recents-lead) | Schematic | 1366x768 | pass | - | 1 |
| Place palette: a symbol just placed leads the empty field under Recent (186712-place-palette-recents-lead) | Schematic | 1920x1080 | pass | - | 1 |
| 3D view: wheel zoom out keeps the scene in view, Place list and Esc, door stays reachable, empty state (186790-3d-navigation-and-editing-fixes) | 3D | 1366x768 | pass | - | 5 |
| 3D view: wheel zoom out keeps the scene in view, Place list and Esc, door stays reachable, empty state (186790-3d-navigation-and-editing-fixes) | 3D | 1920x1080 | pass | - | 5 |
| Work cards: the hot cabinet fixture, build order strip and the cards (187-workpack-hot-cabinet) | 3D | 1366x768 | pass | - | 2 |
| Work cards: the hot cabinet fixture, build order strip and the cards (187-workpack-hot-cabinet) | 3D | 1920x1080 | pass | - | 2 |
| Work cards: the Build order strip prints the step on screen as one card (188-workpack-print-this-step) | 3D | 1366x768 | pass | - | 2 |
| Work cards: the Build order strip prints the step on screen as one card (188-workpack-print-this-step) | 3D | 1920x1080 | pass | - | 2 |
| Work cards: the Heat panel's grilles become cut-out cards (189-workpack-vent-cards) | 3D | 1366x768 | pass | - | 2 |
| Work cards: the Heat panel's grilles become cut-out cards (189-workpack-vent-cards) | 3D | 1920x1080 | pass | - | 2 |
| Work cards: printed, then a cooler layout is applied, the strip says the cards are out of date, #1898 copy (18975-workpack-out-of-date-after-cooler-layout-pr1898) | 3D | 1366x768 | pass | - | 6 |

## Files kept

Exports the run wrote, copied next to this report:

- `files/183-workpack-from-build-order-1366x768-qa_183_work_cards.pdf`
- `files/183-workpack-from-build-order-1920x1080-qa_183_work_cards.pdf`
- `files/185-workpack-bench-output-light-1366x768-qa_185_work_cards.pdf`
- `files/185-workpack-bench-output-light-1920x1080-qa_185_work_cards.pdf`
- `files/187-workpack-hot-cabinet-1366x768-qa_187_work_cards.pdf`
- `files/187-workpack-hot-cabinet-1920x1080-qa_187_work_cards.pdf`
- `files/188-workpack-print-this-step-1366x768-qa_188_work_card_R2.pdf`
- `files/188-workpack-print-this-step-1920x1080-qa_188_work_card_R2.pdf`
- `files/189-workpack-vent-cards-1366x768-qa_189_work_cards.pdf`
- `files/189-workpack-vent-cards-1920x1080-qa_189_work_cards.pdf`
- `files/18975-workpack-out-of-date-after-cooler-layout-pr1898-1366x768-qa_230_work_cards_again.pdf`
- `files/18975-workpack-out-of-date-after-cooler-layout-pr1898-1366x768-qa_230_work_cards.pdf`

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | 3D | 1280x688 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/110-3d-heat-vents-cooling-1280x688-02-finding-1.png |
| F-002 | S4 | 3D | 1280x688 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/110-3d-heat-vents-cooling-1280x688-04-finding-2.png |
| F-003 | S4 | 3D | 1280x688 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/110-3d-heat-vents-cooling-1280x688-06-finding-3.png |
| F-004 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/110-3d-heat-vents-cooling-1366x768-03-finding-4.png |
| F-005 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/110-3d-heat-vents-cooling-1366x768-05-finding-5.png |
| F-006 | S3 | 3D | 1920x1080 | step failed: click_text "Grille, high on the right wall" | shots/111-3d-heat-vents-hover-1920-1920x1080-01-finding-6.png |
| F-007 | S4 | 3D | 1280x688 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/112-3d-heat-panel-row-and-advice-1280x688-02-finding-7.png |
| F-008 | S3 | Heat | 1366x768 | `Apply the moves` not on screen | shots/135-3d-cooler-layout-button-1366x768-04-finding-8.png |
| F-009 | S3 | Heat | 1920x1080 | `Apply the moves` not on screen | shots/135b-3d-cooler-layout-button-1920-1920x1080-04-finding-9.png |
| F-010 | S4 | Cabinet | 1366x768 | 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/150-plc-panel-lesson-1366x768-02-finding-10.png |
| F-011 | S3 | 3D | 1366x768 | `Magnetic field of the drawn currents` not on screen | shots/151-emc-field-3d-1366x768-01-finding-11.png |
| F-012 | S3 | 3D | 1920x1080 | `Magnetic field of the drawn currents` not on screen | shots/151-emc-field-3d-1920x1080-01-finding-12.png |
| F-013 | S4 | 3D | 1280x688 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/160-3d-vents-final-walk-1280x688-02-finding-13.png |
| F-014 | S4 | 3D | 1280x688 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/160-3d-vents-final-walk-1280x688-06-finding-14.png |
| F-015 | S4 | 3D | 1280x688 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/160-3d-vents-final-walk-1280x688-09-finding-15.png |
| F-016 | S4 | 3D | 1280x688 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/160-3d-vents-final-walk-1280x688-11-finding-16.png |
| F-017 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/160-3d-vents-final-walk-1366x768-05-finding-17.png |
| F-018 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/160-3d-vents-final-walk-1366x768-08-finding-18.png |
| F-019 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/160-3d-vents-final-walk-1366x768-10-finding-19.png |
| F-020 | S3 | 3D | 1920x1080 | step failed: click_text Quick | shots/1602-3d-heat-cloud-and-slice-solids-1920x1080-01-finding-20.png |
| F-021 | S4 | 3D | 1280x688 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1604-3d-vents-beside-whatif-1280x688-02-finding-21.png |
| F-022 | S4 | 3D | 1280x688 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1604-3d-vents-beside-whatif-1280x688-04-finding-22.png |
| F-023 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1604-3d-vents-beside-whatif-1366x768-03-finding-23.png |
| F-024 | S4 | 3D | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1604-3d-vents-beside-whatif-1920x1080-02-finding-24.png |
| F-025 | S4 | 3D | 1920x1080 | 6 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1604-3d-vents-beside-whatif-1920x1080-04-finding-25.png |
| F-026 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1630-3d-flow-control-1366x768-02-finding-26.png |
| F-027 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1630-3d-flow-control-1366x768-06-finding-27.png |
| F-028 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1641-3d-heat-flux-legend-1366x768-02-finding-28.png |
| F-029 | S3 | 3D | 1366x768 | `white-hot` not on screen | shots/1810-3d-heat-cloud-same-from-every-angle-1366x768-02-finding-29.png |
| F-030 | S3 | 3D | 1920x1080 | `white-hot` not on screen | shots/1810-3d-heat-cloud-same-from-every-angle-1920x1080-02-finding-30.png |
| F-031 | S4 | 3D | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1810-3d-heat-cloud-same-from-every-angle-1920x1080-06-finding-31.png |
| F-032 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1814-3d-vents-air-in-equals-air-out-1366x768-03-finding-32.png |
| F-033 | S3 | 3D | 1920x1080 | step failed: click_text Quick | shots/1814-3d-vents-air-in-equals-air-out-1920x1080-01-finding-33.png |
| F-034 | S3 | 3D | 1920x1080 | step failed: click_text "G4 coarse mat" | shots/1860-heat-door-seal-filter-mat-1920x1080-04-finding-34.png |
| F-035 | S4 | 3D | 1366x768 | 8 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1861-heat-door-seal-narrow-window-1366x768-03-finding-35.png |
| F-036 | S4 | 3D | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1866-heat-estimate-tag-1366x768-02-finding-36.png |
| F-037 | S3 | 3D | 1920x1080 | `Copy as CSV` not on screen | shots/1866-heat-probes-line-numbers-1920-1920x1080-02-finding-37.png |
| F-038 | S3 | 3D | 1920x1080 | `Along` not on screen | shots/1866-heat-probes-line-numbers-1920-1920x1080-03-finding-38.png |
| F-039 | S3 | 3D | 1366x768 | `Probe:` not on screen | shots/1866-heat-probes-line-numbers-1366x768-01-finding-39.png |
| F-040 | S3 | 3D | 1366x768 | step failed: click_text Pin | shots/1866-heat-probes-line-numbers-1366x768-02-finding-40.png |

### F-001 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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
- Saw: 'Slice' over 'Close window'; 'Off' over ''

![F-001](shots/110-3d-heat-vents-cooling-1280x688-02-finding-1.png)

### F-002 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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
- Saw: '3D hints' over 'Undo'; 'Slice' over 'Close window'; 'Streamlines' over ''

![F-002](shots/110-3d-heat-vents-cooling-1280x688-04-finding-2.png)

### F-003 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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
- Saw: '3D hints' over 'Undo'; 'Slice' over 'Close window'; 'Streamlines' over ''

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

### F-006 S3 step failed: click_text "Grille, high on the right wall"

Scenario `111-3d-heat-vents-hover-1920` at 1920x1080. Kind: step.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text "Add opening"`
8. `wait 10`
9. `click_text "Filter fan, low on the door"`
10. `wait 10`
11. `click_text "Add opening"`
12. `wait 10`
13. `click_text "Grille, high on the right wall"`

- Expected: the step runs
- Saw: no enabled widget labelled `Grille, high on the right wall` (match 1)

![F-006](shots/111-3d-heat-vents-hover-1920-1920x1080-01-finding-6.png)

### F-007 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-007](shots/112-3d-heat-panel-row-and-advice-1280x688-02-finding-7.png)

### F-008 S3 `Apply the moves` not on screen

Scenario `135-3d-cooler-layout-button` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooler-layout.novo`
2. `wait 30`
3. `click_text 3D #1`
4. `wait 30`
5. `click 24 427`
6. `wait 20`
7. `try click_text Cancel`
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
21. `wait_s 120`
22. `shot panel-3d`
23. `click_text "Cooling selection"`
24. `wait 10`
25. `scroll 1190 560 -500`
26. `wait 10`
27. `click_text "Cooler layout"`
28. `wait 3`
29. `shot message`
30. `wait 30`
31. `shot clicked`
32. `wait_s 120`
33. `expect "Apply the moves"`

- Expected: a control or text containing `Apply the moves`
- Saw: not found in the widget tree

![F-008](shots/135-3d-cooler-layout-button-1366x768-04-finding-8.png)

### F-009 S3 `Apply the moves` not on screen

Scenario `135b-3d-cooler-layout-button-1920` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooler-layout.novo`
2. `wait 30`
3. `click_text 3D #1`
4. `wait 30`
5. `click 24 427`
6. `wait 20`
7. `try click_text Cancel`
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
21. `wait_s 120`
22. `shot panel-3d`
23. `click_text "Cooling selection"`
24. `wait 10`
25. `scroll 1740 560 -500`
26. `wait 10`
27. `click_text "Cooler layout"`
28. `wait 3`
29. `shot message`
30. `wait 30`
31. `shot clicked`
32. `wait_s 120`
33. `expect "Apply the moves"`

- Expected: a control or text containing `Apply the moves`
- Saw: not found in the widget tree

![F-009](shots/135b-3d-cooler-layout-button-1920-1920x1080-04-finding-9.png)

### F-010 S4 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `150-plc-panel-lesson` at 1366x768. Kind: layout-maybe.

Steps:

1. `click_text "Learn…"`
2. `wait 15`
3. `text PLC panel`
4. `wait 8`
5. `shot learn-search`
6. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Panel builder'; 'New project' over 'Project lead'; 'Open project…' over 'From loops to a machine'; 'Open example' over 'Start here'; 'Open example' over 'Circuits'

![F-010](shots/150-plc-panel-lesson-1366x768-02-finding-10.png)

### F-011 S3 `Magnetic field of the drawn currents` not on screen

Scenario `151-emc-field-3d` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/emc-field.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 60`
5. `click_text 3D #1`
6. `wait 40`
7. `click 24 464`
8. `wait 60`
9. `click_text "Exposure map" #1`
10. `wait 15`
11. `click 82 652`
12. `wait 15`
13. `expect "Magnetic field of the drawn currents"`

- Expected: a control or text containing `Magnetic field of the drawn currents`
- Saw: not found in the widget tree

![F-011](shots/151-emc-field-3d-1366x768-01-finding-11.png)

### F-012 S3 `Magnetic field of the drawn currents` not on screen

Scenario `151-emc-field-3d` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/emc-field.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 60`
5. `click_text 3D #1`
6. `wait 40`
7. `click 24 464`
8. `wait 60`
9. `click_text "Exposure map" #1`
10. `wait 15`
11. `click 82 652`
12. `wait 15`
13. `expect "Magnetic field of the drawn currents"`

- Expected: a control or text containing `Magnetic field of the drawn currents`
- Saw: not found in the widget tree

![F-012](shots/151-emc-field-3d-1920x1080-01-finding-12.png)

### F-013 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `160-3d-vents-final-walk` at 1280x688. Kind: layout-maybe.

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
22. `shot 01-hot-result`
23. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Off' over ''

![F-013](shots/160-3d-vents-final-walk-1280x688-02-finding-13.png)

### F-014 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `160-3d-vents-final-walk` at 1280x688. Kind: layout-maybe.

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
22. `shot 01-hot-result`
23. `check_layout`
24. `check_blank 01-hot-result`
25. `expect "Cooling selection"`
26. `expect "Cooling selection proposes"`
27. `expect "A grille of about"`
28. `click_text "Add the filter fan and a grille to the cabinet"`
29. `wait 10`
30. `expect "Already added"`
31. `expect "Grille, in the right wall"`
32. `shot 02-fan-and-grille-added-run-started`
33. `wait_s 150`
34. `expect_not "No air moves"`
35. `shot 03-fan-and-grille-result`
36. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '3D hints' over 'Undo'; 'Streamlines' over ''

![F-014](shots/160-3d-vents-final-walk-1280x688-06-finding-14.png)

### F-015 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `160-3d-vents-final-walk` at 1280x688. Kind: layout-maybe.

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
22. `shot 01-hot-result`
23. `check_layout`
24. `check_blank 01-hot-result`
25. `expect "Cooling selection"`
26. `expect "Cooling selection proposes"`
27. `expect "A grille of about"`
28. `click_text "Add the filter fan and a grille to the cabinet"`
29. `wait 10`
30. `expect "Already added"`
31. `expect "Grille, in the right wall"`
32. `shot 02-fan-and-grille-added-run-started`
33. `wait_s 150`
34. `expect_not "No air moves"`
35. `shot 03-fan-and-grille-result`
36. `check_layout`
37. `check_blank 03-fan-and-grille-result`
38. `answer_dialog ~/Documents/KoperCAD/vents-final-walk.kopercad`
39. `key ctrl+shift+s`
40. `wait 20`
41. `expect_file ~/Documents/KoperCAD/vents-final-walk.kopercad 4000`
42. `open ~/Documents/KoperCAD/vents-final-walk.kopercad`
43. `wait 20`
44. `click_text 3D #1`
45. `wait 30`
46. `click_text Heat #1`
47. `wait 20`
48. `expect "Filter fan"`
49. `expect "Grille, in the right wall"`
50. `shot 05-reopened`
51. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Streamlines' over ''

![F-015](shots/160-3d-vents-final-walk-1280x688-09-finding-15.png)

### F-016 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `160-3d-vents-final-walk` at 1280x688. Kind: layout-maybe.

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
22. `shot 01-hot-result`
23. `check_layout`
24. `check_blank 01-hot-result`
25. `expect "Cooling selection"`
26. `expect "Cooling selection proposes"`
27. `expect "A grille of about"`
28. `click_text "Add the filter fan and a grille to the cabinet"`
29. `wait 10`
30. `expect "Already added"`
31. `expect "Grille, in the right wall"`
32. `shot 02-fan-and-grille-added-run-started`
33. `wait_s 150`
34. `expect_not "No air moves"`
35. `shot 03-fan-and-grille-result`
36. `check_layout`
37. `check_blank 03-fan-and-grille-result`
38. `answer_dialog ~/Documents/KoperCAD/vents-final-walk.kopercad`
39. `key ctrl+shift+s`
40. `wait 20`
41. `expect_file ~/Documents/KoperCAD/vents-final-walk.kopercad 4000`
42. `open ~/Documents/KoperCAD/vents-final-walk.kopercad`
43. `wait 20`
44. `click_text 3D #1`
45. `wait 30`
46. `click_text Heat #1`
47. `wait 20`
48. `expect "Filter fan"`
49. `expect "Grille, in the right wall"`
50. `shot 05-reopened`
51. `check_layout`
52. `wait_s 45`
53. `shot 06-second-run`
54. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Streamlines' over ''

![F-016](shots/160-3d-vents-final-walk-1280x688-11-finding-16.png)

### F-017 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `160-3d-vents-final-walk` at 1366x768. Kind: layout-maybe.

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
22. `shot 01-hot-result`
23. `check_layout`
24. `check_blank 01-hot-result`
25. `expect "Cooling selection"`
26. `expect "Cooling selection proposes"`
27. `expect "A grille of about"`
28. `click_text "Add the filter fan and a grille to the cabinet"`
29. `wait 10`
30. `expect "Already added"`
31. `expect "Grille, in the right wall"`
32. `shot 02-fan-and-grille-added-run-started`
33. `wait_s 150`
34. `expect_not "No air moves"`
35. `shot 03-fan-and-grille-result`
36. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-017](shots/160-3d-vents-final-walk-1366x768-05-finding-17.png)

### F-018 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `160-3d-vents-final-walk` at 1366x768. Kind: layout-maybe.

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
22. `shot 01-hot-result`
23. `check_layout`
24. `check_blank 01-hot-result`
25. `expect "Cooling selection"`
26. `expect "Cooling selection proposes"`
27. `expect "A grille of about"`
28. `click_text "Add the filter fan and a grille to the cabinet"`
29. `wait 10`
30. `expect "Already added"`
31. `expect "Grille, in the right wall"`
32. `shot 02-fan-and-grille-added-run-started`
33. `wait_s 150`
34. `expect_not "No air moves"`
35. `shot 03-fan-and-grille-result`
36. `check_layout`
37. `check_blank 03-fan-and-grille-result`
38. `answer_dialog ~/Documents/KoperCAD/vents-final-walk.kopercad`
39. `key ctrl+shift+s`
40. `wait 20`
41. `expect_file ~/Documents/KoperCAD/vents-final-walk.kopercad 4000`
42. `open ~/Documents/KoperCAD/vents-final-walk.kopercad`
43. `wait 20`
44. `click_text 3D #1`
45. `wait 30`
46. `click_text Heat #1`
47. `wait 20`
48. `expect "Filter fan"`
49. `expect "Grille, in the right wall"`
50. `shot 05-reopened`
51. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-018](shots/160-3d-vents-final-walk-1366x768-08-finding-18.png)

### F-019 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `160-3d-vents-final-walk` at 1366x768. Kind: layout-maybe.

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
22. `shot 01-hot-result`
23. `check_layout`
24. `check_blank 01-hot-result`
25. `expect "Cooling selection"`
26. `expect "Cooling selection proposes"`
27. `expect "A grille of about"`
28. `click_text "Add the filter fan and a grille to the cabinet"`
29. `wait 10`
30. `expect "Already added"`
31. `expect "Grille, in the right wall"`
32. `shot 02-fan-and-grille-added-run-started`
33. `wait_s 150`
34. `expect_not "No air moves"`
35. `shot 03-fan-and-grille-result`
36. `check_layout`
37. `check_blank 03-fan-and-grille-result`
38. `answer_dialog ~/Documents/KoperCAD/vents-final-walk.kopercad`
39. `key ctrl+shift+s`
40. `wait 20`
41. `expect_file ~/Documents/KoperCAD/vents-final-walk.kopercad 4000`
42. `open ~/Documents/KoperCAD/vents-final-walk.kopercad`
43. `wait 20`
44. `click_text 3D #1`
45. `wait 30`
46. `click_text Heat #1`
47. `wait 20`
48. `expect "Filter fan"`
49. `expect "Grille, in the right wall"`
50. `shot 05-reopened`
51. `check_layout`
52. `wait_s 45`
53. `shot 06-second-run`
54. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-019](shots/160-3d-vents-final-walk-1366x768-10-finding-19.png)

### F-020 S3 step failed: click_text Quick

Scenario `1602-3d-heat-cloud-and-slice-solids` at 1920x1080. Kind: step.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait 10`
9. `click_text "Settings for the next run"`
10. `wait 10`
11. `click_text Quick`

- Expected: the step runs
- Saw: no enabled widget labelled `Quick` (match 1)

![F-020](shots/1602-3d-heat-cloud-and-slice-solids-1920x1080-01-finding-20.png)

### F-021 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1604-3d-vents-beside-whatif` at 1280x688. Kind: layout-maybe.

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
22. `click_text "Cooling what-if"`
23. `wait 20`
24. `shot 01-whatif-open`
25. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Slice' over 'Close window'; 'Off' over ''

![F-021](shots/1604-3d-vents-beside-whatif-1280x688-02-finding-21.png)

### F-022 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1604-3d-vents-beside-whatif` at 1280x688. Kind: layout-maybe.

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
22. `click_text "Cooling what-if"`
23. `wait 20`
24. `shot 01-whatif-open`
25. `check_layout`
26. `expect "Cooling selection proposes"`
27. `click_text "Add the filter fan and a grille to the cabinet"`
28. `wait 10`
29. `expect "Already added"`
30. `shot 02-added`
31. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '3D hints' over 'Undo'; 'Slice' over 'Close window'; 'Streamlines' over ''

![F-022](shots/1604-3d-vents-beside-whatif-1280x688-04-finding-22.png)

### F-023 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1604-3d-vents-beside-whatif` at 1366x768. Kind: layout-maybe.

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
22. `click_text "Cooling what-if"`
23. `wait 20`
24. `shot 01-whatif-open`
25. `check_layout`
26. `expect "Cooling selection proposes"`
27. `click_text "Add the filter fan and a grille to the cabinet"`
28. `wait 10`
29. `expect "Already added"`
30. `shot 02-added`
31. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-023](shots/1604-3d-vents-beside-whatif-1366x768-03-finding-23.png)

### F-024 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1604-3d-vents-beside-whatif` at 1920x1080. Kind: layout-maybe.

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
22. `click_text "Cooling what-if"`
23. `wait 20`
24. `shot 01-whatif-open`
25. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Warning: Device off its rail's middle (a...' over 'Add opening'; 'Warning: Device off its rail's middle' over 'Add opening'; 'Warning: Device off its rail's middle (a...' over 'light powder coat'

![F-024](shots/1604-3d-vents-beside-whatif-1920x1080-02-finding-24.png)

### F-025 S4 6 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1604-3d-vents-beside-whatif` at 1920x1080. Kind: layout-maybe.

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
22. `click_text "Cooling what-if"`
23. `wait 20`
24. `shot 01-whatif-open`
25. `check_layout`
26. `expect "Cooling selection proposes"`
27. `click_text "Add the filter fan and a grille to the cabinet"`
28. `wait 10`
29. `expect "Already added"`
30. `shot 02-added`
31. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Warning: Device off its rail's middle (a...' over 'Add fan inside'; 'Warning: Device off its rail's middle' over 'Grille'; 'Warning: Device off its rail's middle' over 'Grille'; 'Warning: Device off its rail's middle (a...' over 'Add opening'; 'Warning: Device off its rail's middle' over 'Add opening'

![F-025](shots/1604-3d-vents-beside-whatif-1920x1080-04-finding-25.png)

### F-026 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1630-3d-flow-control` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-vents-four-grilles.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait 10`
9. `click_text "Settings for the next run"`
10. `wait 10`
11. `click_text Quick`
12. `wait 10`
13. `click_text Simulate #2`
14. `wait_s 170`
15. `expect_not "Locked while the run goes"`
16. `expect "Through-flow"`
17. `shot 01-streamlines-calm`
18. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-026](shots/1630-3d-flow-control-1366x768-02-finding-26.png)

### F-027 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1630-3d-flow-control` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-vents-four-grilles.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait 10`
9. `click_text "Settings for the next run"`
10. `wait 10`
11. `click_text Quick`
12. `wait 10`
13. `click_text Simulate #2`
14. `wait_s 170`
15. `expect_not "Locked while the run goes"`
16. `expect "Through-flow"`
17. `shot 01-streamlines-calm`
18. `check_layout`
19. `check_blank 01-streamlines-calm`
20. `click_text Streamlines`
21. `click_text "Speed map"`
22. `wait 10`
23. `shot 02-speed-map`
24. `click_text "Speed map"`
25. `click_text Arrows`
26. `wait 10`
27. `shot 03-arrows`
28. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-027](shots/1630-3d-flow-control-1366x768-06-finding-27.png)

### F-028 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1641-3d-heat-flux-legend` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-vents-four-grilles.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait 10`
9. `click_text "Settings for the next run"`
10. `wait 10`
11. `click_text Quick`
12. `wait 10`
13. `click_text Simulate #2`
14. `wait_s 170`
15. `expect_not "Locked while the run goes"`
16. `click_text "Heat flow"`
17. `wait 20`
18. `shot 01-heat-flow-key`
19. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-028](shots/1641-3d-heat-flux-legend-1366x768-02-finding-28.png)

### F-029 S3 `white-hot` not on screen

Scenario `1810-3d-heat-cloud-same-from-every-angle` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait 10`
9. `click_text "Settings for the next run"`
10. `wait 10`
11. `click_text Quick`
12. `wait 10`
13. `click_text Simulate #2`
14. `wait_s 200`
15. `expect_not "Preliminary"`
16. `click_text Cloud`
17. `wait 20`
18. `shot cloud-default-view`
19. `expect "white-hot"`

- Expected: a control or text containing `white-hot`
- Saw: not found in the widget tree

![F-029](shots/1810-3d-heat-cloud-same-from-every-angle-1366x768-02-finding-29.png)

### F-030 S3 `white-hot` not on screen

Scenario `1810-3d-heat-cloud-same-from-every-angle` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait 10`
9. `click_text "Settings for the next run"`
10. `wait 10`
11. `click_text Quick`
12. `wait 10`
13. `click_text Simulate #2`
14. `wait_s 200`
15. `expect_not "Preliminary"`
16. `click_text Cloud`
17. `wait 20`
18. `shot cloud-default-view`
19. `expect "white-hot"`

- Expected: a control or text containing `white-hot`
- Saw: not found in the widget tree

![F-030](shots/1810-3d-heat-cloud-same-from-every-angle-1920x1080-02-finding-30.png)

### F-031 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1810-3d-heat-cloud-same-from-every-angle` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait 10`
9. `click_text "Settings for the next run"`
10. `wait 10`
11. `click_text Quick`
12. `wait 10`
13. `click_text Simulate #2`
14. `wait_s 200`
15. `expect_not "Preliminary"`
16. `click_text Cloud`
17. `wait 20`
18. `shot cloud-default-view`
19. `expect "white-hot"`
20. `key ctrl+k`
21. `wait 10`
22. `text Top view`
23. `wait 10`
24. `key Enter`
25. `wait 30`
26. `shot cloud-top`
27. `key ctrl+k`
28. `wait 10`
29. `text Front view`
30. `wait 10`
31. `key Enter`
32. `wait 30`
33. `shot cloud-front`
34. `key ctrl+k`
35. `wait 10`
36. `text Isometric view`
37. `wait 10`
38. `key Enter`
39. `wait 30`
40. `shot cloud-isometric`
41. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Off' over ''

![F-031](shots/1810-3d-heat-cloud-same-from-every-angle-1920x1080-06-finding-31.png)

### F-032 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1814-3d-vents-air-in-equals-air-out` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait 10`
9. `click_text "Settings for the next run"`
10. `wait 10`
11. `click_text Quick`
12. `wait 10`
13. `click_text Simulate #2`
14. `wait_s 200`
15. `expect_not "Preliminary"`
16. `move 700 650`
17. `wait 10`
18. `click_text "Cooling selection"`
19. `wait 10`
20. `click_text "Add the filter fan and a grille to the cabinet"`
21. `wait 20`
22. `shot 01-before-the-run-with-openings`
23. `wait_s 300`
24. `expect_not "Preliminary"`
25. `expect "Through-flow"`
26. `expect "air in"`
27. `expect "m³/h (model)"`
28. `expect_not "Model estimate, not a measurement"`
29. `shot 02-vents-and-fans-balance`
30. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-032](shots/1814-3d-vents-air-in-equals-air-out-1366x768-03-finding-32.png)

### F-033 S3 step failed: click_text Quick

Scenario `1814-3d-vents-air-in-equals-air-out` at 1920x1080. Kind: step.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait 10`
9. `click_text "Settings for the next run"`
10. `wait 10`
11. `click_text Quick`

- Expected: the step runs
- Saw: no enabled widget labelled `Quick` (match 1)

![F-033](shots/1814-3d-vents-air-in-equals-air-out-1920x1080-01-finding-33.png)

### F-034 S3 step failed: click_text "G4 coarse mat"

Scenario `1860-heat-door-seal-filter-mat` at 1920x1080. Kind: step.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `expect "Door seal"`
8. `click_text "Leaks"`
9. `wait 10`
10. `expect "Leaks about"`
11. `expect "(model)"`
12. `shot door-seal-on`
13. `click_text "Add opening"`
14. `wait 10`
15. `click_text "Grille, high on the right wall"`
16. `wait 20`
17. `move 170 560`
18. `scroll 170 560 -300`
19. `wait 10`
20. `expect "Filter mat"`
21. `shot grille-added`
22. `wait 40`
23. `click_text "None"`
24. `wait 5`
25. `shot filter-menu`
26. `wait 5`
27. `click_text "G4 coarse mat"`

- Expected: the step runs
- Saw: no enabled widget labelled `G4 coarse mat` (match 1)

![F-034](shots/1860-heat-door-seal-filter-mat-1920x1080-04-finding-34.png)

### F-035 S4 8 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1861-heat-door-seal-narrow-window` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `expect "Door seal"`
8. `click_text "Leaks"`
9. `wait 10`
10. `expect "Leaks about"`
11. `expect "(model)"`
12. `shot door-seal-on`
13. `check_layout`
14. `click_text "Add opening"`
15. `wait 10`
16. `click_text "Grille, high on the right wall"`
17. `wait 20`
18. `move 170 560`
19. `scroll 170 560 -300`
20. `wait 40`
21. `expect "Filter mat"`
22. `shot filter-row-reached`
23. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Draw' over 'Leaks'; 'View' over 'IP54'; 'Help' over '1  Grille, in the right wall'; 'Plate' over '1  Grille, in the right wall'; 'Walls' over '1  Grille, in the right wall'

![F-035](shots/1861-heat-door-seal-narrow-window-1366x768-03-finding-35.png)

### F-036 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1866-heat-estimate-tag` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-cooling-spec-catalogue.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `try click_text Cancel`
8. `wait_s 5`
9. `try click_text Auto #1`
10. `wait 10`
11. `wait 30`
12. `try click_text Cancel`
13. `wait 30`
14. `try click_text Cancel`
15. `wait 20`
16. `click_text "Settings for the next run"`
17. `wait 10`
18. `click_text Quick`
19. `wait_s 3`
20. `click_text Simulate #2`
21. `wait_s 120`
22. `expect "(estimate)"`
23. `click_text Probe`
24. `wait 10`
25. `click_text Line`
26. `wait 20`
27. `expect "Pick two points"`
28. `expect "(estimate)"`
29. `shot estimate-tag`
30. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Off' over ''; '' over 'Keep as A'

![F-036](shots/1866-heat-estimate-tag-1366x768-02-finding-36.png)

### F-037 S3 `Copy as CSV` not on screen

Scenario `1866-heat-probes-line-numbers-1920` at 1920x1080. Kind: expect.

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
22. `click_text Probe`
23. `wait 10`
24. `click 900 520`
25. `wait 10`
26. `expect "Probe:"`
27. `click_text Pin`
28. `wait 10`
29. `shot pinned`
30. `click_text Line`
31. `wait 10`
32. `click 880 480`
33. `click 1050 720`
34. `wait 20`
35. `expect "Copy as CSV"`

- Expected: a control or text containing `Copy as CSV`
- Saw: not found in the widget tree

![F-037](shots/1866-heat-probes-line-numbers-1920-1920x1080-02-finding-37.png)

### F-038 S3 `Along` not on screen

Scenario `1866-heat-probes-line-numbers-1920` at 1920x1080. Kind: expect.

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
22. `click_text Probe`
23. `wait 10`
24. `click 900 520`
25. `wait 10`
26. `expect "Probe:"`
27. `click_text Pin`
28. `wait 10`
29. `shot pinned`
30. `click_text Line`
31. `wait 10`
32. `click 880 480`
33. `click 1050 720`
34. `wait 20`
35. `expect "Copy as CSV"`
36. `expect "Along"`

- Expected: a control or text containing `Along`
- Saw: not found in the widget tree

![F-038](shots/1866-heat-probes-line-numbers-1920-1920x1080-03-finding-38.png)

### F-039 S3 `Probe:` not on screen

Scenario `1866-heat-probes-line-numbers` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait_s 5`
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
19. `wait_s 3`
20. `click_text Simulate #2`
21. `wait_s 200`
22. `try click 462 146`
23. `wait 10`
24. `click_text Probe`
25. `wait 10`
26. `click 850 450`
27. `wait 10`
28. `expect "Probe:"`

- Expected: a control or text containing `Probe:`
- Saw: not found in the widget tree

![F-039](shots/1866-heat-probes-line-numbers-1366x768-01-finding-39.png)

### F-040 S3 step failed: click_text Pin

Scenario `1866-heat-probes-line-numbers` at 1366x768. Kind: step.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait_s 5`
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
19. `wait_s 3`
20. `click_text Simulate #2`
21. `wait_s 200`
22. `try click 462 146`
23. `wait 10`
24. `click_text Probe`
25. `wait 10`
26. `click 850 450`
27. `wait 10`
28. `expect "Probe:"`
29. `click_text Pin`

- Expected: the step runs
- Saw: no enabled widget labelled `Pin` (match 1)

![F-040](shots/1866-heat-probes-line-numbers-1366x768-02-finding-40.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
