# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 111 run(s): 101 passed, 10 failed; 51 finding(s) (24 blocking, S1 to S3).

Program: `/home/user/target-main/debug/kopercad`, built 1796100652 (unix time), source at git 65dda09471.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Cooling advice: after adding a pair, the 3D run is put next to the 2D prediction, #1898 copy (18980-3d-cooling-advice-2d-vs-3d-comparison-pr1898) | 3D | 1366x768 | pass | - | 3 |
| Cooling advice: after adding a pair, the 3D run is put next to the 2D prediction, #1898 copy (18980-3d-cooling-advice-2d-vs-3d-comparison-pr1898) | 3D | 1920x1080 | pass | - | 3 |
| Preferences and the status bar at 200 % interface size (1901-prefs-interface-200) | Layout | 1366x768 | pass | - | 4 |
| Preferences and the status bar at 200 % interface size (1901-prefs-interface-200) | Layout | 1920x1080 | pass | F-001, F-002 | 6 |
| Dialogs in a small window: Done and the Save changes buttons stay in view (1902-small-window-dialogs) | Layout | 1366x768 | pass | F-003 | 6 |
| Keyboard focus ring on a segment and a long submenu that scrolls (1903-focus-and-submenu) | Layout | 1366x768 | pass | - | 5 |
| Keyboard focus ring on a segment and a long submenu that scrolls (1903-focus-and-submenu) | Layout | 1920x1080 | pass | - | 5 |
| 3D Heat: a fan inside the cabinet goes into a Quick 3D run and the run finishes (1942-3d-heat-fan-inside-quick-run) | 3D | 1366x768 | pass | - | 1 |
| 3D Heat: a fan inside the cabinet goes into a Quick 3D run and the run finishes (1942-3d-heat-fan-inside-quick-run) | 3D | 1920x1080 | pass | - | 1 |
| Work cards: wiring openings and a filter fan become cut-out cards (196-workpack-wiring-opening-cards) | 3D | 1366x768 | pass | - | 2 |
| Work cards: wiring openings and a filter fan become cut-out cards (196-workpack-wiring-opening-cards) | 3D | 1920x1080 | pass | - | 2 |
| 3D Heat: Shell setup in Vents and fans, model words visible without hovering (19690-3d-heat-shell-setup) | 3D | 1366x768 | pass | - | 2 |
| 3D Heat: Shell setup in Vents and fans, model words visible without hovering (19690-3d-heat-shell-setup) | 3D | 1920x1080 | pass | - | 2 |
| 3D Heat: Cabinet shell block after a run shows the heat split and face temperatures as model (19691-3d-heat-shell-result) | 3D | 1366x768 | fail | F-004 | 3 |
| 3D Heat: Cabinet shell block after a run shows the heat split and face temperatures as model (19691-3d-heat-shell-result) | 3D | 1920x1080 | pass | - | 2 |
| Crane simulation example: the 3D view shows the mounting plate coloured by temperature after the heat run (1990-crane-sim-cabinet-temperatures) | Heat | 1366x768 | pass | - | 4 |
| Crane simulation example: the 3D view shows the mounting plate coloured by temperature after the heat run (1990b-crane-sim-cabinet-temperatures-1920) | Heat | 1920x1080 | pass | - | 4 |
| 3D heat: plate, wall and door maps colour the surfaces, and the opacity is lighter (the view from behind is covered by unit tests) (1991-3d-heat-surface-maps) | Heat | 1366x768 | pass | - | 5 |
| 3D heat: plate, wall and door maps colour the surfaces, and the opacity is lighter (the view from behind is covered by unit tests) (1991-3d-heat-surface-maps) | Heat | 1920x1080 | pass | - | 5 |
| 3D vents: the proposal card with a grille already in the cabinet adds only the fan (200-3d-vents-card-with-grille) | 3D | 1366x768 | pass | F-005 | 4 |
| 3D vents: the proposal card with a grille already in the cabinet adds only the fan (200-3d-vents-card-with-grille) | 3D | 1920x1080 | pass | - | 3 |
| Heat runs when no inside size is stored; Inside and door, Use enclosure and Power loss missing (2006-heat-no-inside-stored) | Heat | 1366x768 | pass | F-006 | 4 |
| Heat runs when no inside size is stored; Inside and door, Use enclosure and Power loss missing (2006-heat-no-inside-stored) | Heat | 1920x1080 | pass | - | 3 |
| 3D vents: a grille that is too small is said so and the proposal brings its own (201-3d-vents-small-grille-sentence) | 3D | 1366x768 | pass | F-007 | 3 |
| 3D vents: a grille that is too small is said so and the proposal brings its own (201-3d-vents-small-grille-sentence) | 3D | 1920x1080 | pass | - | 2 |
| Placing proposes wires, triangles do not block wiring, cable takes all cores (2010-quiet-autowire) | Schematic | 1366x768 | pass | - | 4 |
| New library folders, search words and wrapped tile names in the Place palette (20130-library-gaps-palette) | Schematic | 1366x768 | pass | - | 6 |
| New library folders, search words and wrapped tile names in the Place palette (20130-library-gaps-palette) | Schematic | 1920x1080 | pass | - | 6 |
| Placing proposes wires, triangles do not block wiring, cable takes all cores (2015-quiet-autowire-1920) | Schematic | 1920x1080 | pass | - | 4 |
| 3D vents: a device within half a kelvin of its limit reads at its limit (202-3d-vents-device-at-its-limit) | 3D | 1366x768 | pass | F-008 | 3 |
| 3D vents: a device within half a kelvin of its limit reads at its limit (202-3d-vents-device-at-its-limit) | 3D | 1920x1080 | pass | - | 2 |
| 3D Heat: Hot spots rows and a Heat-up frame word the margin the way the number reads (2041-heat-margin-words-hot-spots-and-heat-up) | Heat | 1366x768 | pass | - | 3 |
| (wide) 3D Heat: Hot spots rows and a Heat-up frame word the margin the way the number reads (2042-heat-margin-words-hot-spots-and-heat-up-wide) | Heat | 1920x1080 | pass | - | 3 |
| Learning suite: Home, a path, a topic, search and the level chips (21-learning-suite) | Learning | 1366x768 | pass | F-009, F-010, F-011, F-012, F-013, F-014, F-015 | 14 |
| Learning suite: Home, a path, a topic, search and the level chips (21-learning-suite) | Learning | 1920x1080 | pass | - | 7 |
| Parts import from the palette: the table importer, and no old error over it (21-parts-import-palette) | Parts | 1366x768 | pass | - | 2 |
| Parts import from the palette: the table importer, and no old error over it (21-parts-import-palette) | Parts | 1920x1080 | pass | - | 2 |
| Work cards: the PDF asks where to save, then says the folder (213-workpack-asks-where) | 3D | 1366x768 | pass | - | 2 |
| Work cards: the PDF asks where to save, then says the folder (213-workpack-asks-where) | 3D | 1920x1080 | pass | - | 2 |
| Work cards: cancelling the save dialog writes nothing (214-workpack-cancel-writes-nothing) | 3D | 1366x768 | pass | - | 2 |
| Work cards: cancelling the save dialog writes nothing (214-workpack-cancel-writes-nothing) | 3D | 1920x1080 | pass | - | 2 |
| Cooling what-if: the window leaves the Heat panel and the 3D picture usable (215-whatif-leaves-heat-panel) | 3D | 1366x768 | pass | F-016, F-017 | 5 |
| Cooling what-if: the window leaves the Heat panel and the 3D picture usable (215-whatif-leaves-heat-panel) | 3D | 1920x1080 | pass | F-018, F-019 | 5 |
| Work cards: cable cores read run cable, tools row counts cut wires, outside strip size and header (218-workcards-cores-run-cable) | 3D | 1366x768 | pass | - | 2 |
| Work cards: cable cores read run cable, tools row counts cut wires, outside strip size and header (218-workcards-cores-run-cable) | 3D | 1920x1080 | pass | - | 2 |
| EMC fix-it: the preview card in the Light theme, and Cancel leaves the project alone (221-emc-fixit-preview-light) | Cabinet | 1366x768 | pass | F-020, F-021 | 5 |
| EMC fix-it: the preview card in the Light theme, and Cancel leaves the project alone (221-emc-fixit-preview-light) | Cabinet | 1920x1080 | pass | F-022, F-023 | 5 |
| 3D vents: several small grilles count together as the way out for the proposed fan (230-3d-vents-grilles-add-up) | 3D | 1366x768 | pass | F-024 | 3 |
| 3D vents: several small grilles count together as the way out for the proposed fan (230-3d-vents-grilles-add-up) | 3D | 1920x1080 | pass | - | 2 |
| Work cards: printed, then a cooler layout is applied, the strip says the cards are out of date (230-workpack-out-of-date-after-cooler-layout) | 3D | 1366x768 | pass | - | 6 |
| 3D vents: a device within half a kelvin of its limit says so on the label and in the panel line (231-3d-vents-at-its-limit-wording) | 3D | 1366x768 | pass | F-025 | 3 |
| 3D vents: a device within half a kelvin of its limit says so on the label and in the panel line (231-3d-vents-at-its-limit-wording) | 3D | 1920x1080 | pass | - | 2 |
| 3D vents: a device a hair over its limit reads just over on the label and in the panel line (232-3d-vents-just-over) | 3D | 1366x768 | pass | F-026 | 3 |
| 3D vents: a device a hair over its limit reads just over on the label and in the panel line (232-3d-vents-just-over) | 3D | 1920x1080 | pass | - | 2 |
| 3D vents: a big flow gets a wide grille that runs along the wall (240-3d-vents-big-flow-wide-grille) | 3D | 1366x768 | pass | - | 2 |
| 3D vents: a big flow gets a wide grille that runs along the wall (240-3d-vents-big-flow-wide-grille) | 3D | 1920x1080 | pass | - | 2 |
| Preferences docked beside the Inspector: every section and Done in view, Esc closes (1366x768) (2492-prefs-docked-inspector) | Layout | 1366x768 | pass | - | 1 |
| 3D heat strip: the cabinet and panels stay where they are when the first result arrives (short window) (250-3d-heat-strip-room-short-window) | 3D | 1280x688 | pass | F-027 | 3 |
| 3D heat strip: the cabinet and panels stay where they are when the first result arrives (short window) (250-3d-heat-strip-room-short-window) | 3D | 1366x768 | pass | - | 2 |
| Heat: the temperature scale of a 285 degree cabinet keeps its labels apart (250-heat-scale-hot-cabinet) | 3D | 1366x768 | pass | - | 2 |
| Heat: the temperature scale of a 285 degree cabinet keeps its labels apart (250-heat-scale-hot-cabinet) | 3D | 1920x1080 | pass | - | 2 |
| 3D: the wire heat fold stays when no wires are routed and says why, and the EMC button says it is off (260-3d-empty-wire-heat-and-emc-hint) | 3D | 1366x768 | pass | - | 3 |
| 3D: the wire heat fold stays when no wires are routed and says why, and the EMC button says it is off (260-3d-empty-wire-heat-and-emc-hint) | 3D | 1920x1080 | pass | - | 3 |
| 3D heat strip: airflow, shell, heat flow and devices on in a short window keep the panels in place (270-3d-heat-strip-two-layer-rows-short-window) | 3D | 1280x688 | fail | F-028 | 2 |
| 3D heat strip: airflow, shell, heat flow and devices on in a short window keep the panels in place (270-3d-heat-strip-two-layer-rows-short-window) | 3D | 1366x768 | pass | F-029 | 3 |
| Preferences: the docked panel is tall enough to reach every row, and the rest scrolls (2840-preferences-panel-height) | Windows | 1366x768 | pass | - | 1 |
| Preferences: the docked panel is tall enough to reach every row, and the rest scrolls (2840-preferences-panel-height) | Windows | 1920x1080 | pass | - | 1 |
| Heat legend: the preview note comes first, and the heat map's labels and legend follow the light theme (290-heat-legend-preview-note-and-light) | Cabinet | 1366x768 | pass | - | 4 |
| Heat legend: the preview note comes first, and the heat map's labels and legend follow the light theme (290-heat-legend-preview-note-and-light) | Cabinet | 1920x1080 | pass | - | 4 |
| 3D: the ground grid is under the cabinet and the Layers row switches it (2910-3d-ground-grid) | 3D | 1366x768 | fail | F-030, F-031 | 4 |
| 3D: the ground grid is under the cabinet and the Layers row switches it (2910-3d-ground-grid) | 3D | 1920x1080 | fail | F-032, F-033 | 4 |
| Preferences: the 3D view page holds quality, lens, first view, unit and what is on at start (2911-3d-settings-page) | 3D | 1366x768 | fail | F-034, F-035, F-036, F-037, F-038, F-039 | 7 |
| Preferences: the 3D view page holds quality, lens, first view, unit and what is on at start (2911-3d-settings-page) | 3D | 1920x1080 | fail | F-040, F-041, F-042, F-043, F-044, F-045 | 7 |
| Cabinet plate: EMC findings the engine gives no place (motor cable shield, pigtail) are marked at their drive and pigtail end (300-emc-unplaced-findings-marked) | Cabinet | 1366x768 | pass | - | 5 |
| Heat: the airflow lines keep a light edge in the Light theme (300-heat-airflow-lines-light) | Cabinet | 1366x768 | pass | - | 3 |
| Heat: the airflow lines keep a light edge in the Light theme (300-heat-airflow-lines-light) | Cabinet | 1920x1080 | pass | - | 3 |
| Work cards: cut-out cards come first and the template axes carry mm (C-74, C-75) (300-workpack-cutouts-first) | 3D | 1366x768 | pass | - | 2 |
| Work cards: cut-out cards come first and the template axes carry mm (C-74, C-75) (300-workpack-cutouts-first) | 3D | 1920x1080 | pass | - | 2 |
| Cabinet plate (1920x1080): EMC findings the engine gives no place (motor cable shield, pigtail) are marked at their drive and pigtail end (301-emc-unplaced-findings-marked-1920) | Cabinet | 1920x1080 | pass | - | 5 |
| 3D Heat: fan opening in motion (run with KOPERCAD_MOTION=1) (303-fan-motion-live) | 3D | 1366x768 | pass | - | 2 |
| 3D Heat: fan opening in motion (run with KOPERCAD_MOTION=1) (303-fan-motion-live) | 3D | 1920x1080 | pass | - | 2 |
| 3D Heat: with Reduce motion on, a fan opening stays a still frame (304-fan-reduce-motion) | 3D | 1366x768 | pass | - | 4 |
| 3D Heat: with Reduce motion on, a fan opening stays a still frame (304-fan-reduce-motion) | 3D | 1920x1080 | pass | - | 4 |
| 3D Heat: a fan opening draws the same still picture under the test harness (305-fan-motion-still) | 3D | 1366x768 | pass | - | 2 |
| 3D Heat: a fan opening draws the same still picture under the test harness (305-fan-motion-still) | 3D | 1920x1080 | pass | - | 2 |
| Cooling selection: a proposed fan gets a small slow fan icon (still under the harness) (306-cooling-fan-icon) | 3D | 1366x768 | pass | - | 2 |
| Cooling selection: a proposed fan gets a small slow fan icon (still under the harness) (306-cooling-fan-icon) | 3D | 1920x1080 | pass | - | 2 |
| 3D: the drill cue marks new plate holes (run with KOPERCAD_MOTION=hold; still under the harness) (307-drill-cue-3d) | 3D | 1366x768 | pass | - | 2 |
| 3D: the drill cue marks new plate holes (run with KOPERCAD_MOTION=hold; still under the harness) (307-drill-cue-3d) | 3D | 1920x1080 | pass | - | 2 |
| Issues: the row of a chosen problem has a soft highlight, in dark, Light and Reduce motion (run with KOPERCAD_MOTION=hold; still under the harness) (308-problem-highlight) | Reports | 1366x768 | pass | - | 4 |
| Cable runs in 3D: Wire runs list, Run card, lit path (31-cable-runs-3d) | 3D | 1366x768 | fail | F-046 | 4 |
| Cable runs in 3D: Wire runs list, Run card, lit path (31-cable-runs-3d) | 3D | 1920x1080 | fail | F-047 | 4 |
| Wire runs panel keeps clear of the Inspector and the other 3D panels (32-wire-runs-panel) | 3D | 1366x768 | pass | - | 4 |
| Wire runs panel keeps clear of the Inspector and the other 3D panels (32-wire-runs-panel) | 3D | 1920x1080 | pass | - | 4 |
| Kitting: the Reports menu and the command search find the kitting list (321-kitting-command-and-palette) | Reports | 1366x768 | pass | - | 2 |
| Kitting: the Reports menu and the command search find the kitting list (321-kitting-command-and-palette) | Reports | 1920x1080 | pass | - | 2 |
| Run card: bend radius and heat neighbour checks (models), read at the foot of the card (33-run-card-checks) | 3D | 1366x768 | pass | - | 2 |
| Run card: bend radius and heat neighbour checks (models), read at the foot of the card (33-run-card-checks) | 3D | 1920x1080 | pass | - | 2 |
| The wire tool names the pin it would connect to (1366x768) (332-wire-pin-label-1366) | Schematic | 1366x768 | pass | - | 3 |
| The wire tool names the pin it would connect to (1920x1080) (333-wire-pin-label-1920) | Schematic | 1920x1080 | pass | - | 3 |
| The quiet toast and the refusal mark in the Light look (334-polish-light-look) | Schematic | 1366x768 | pass | - | 2 |
| The quiet toast and the refusal mark in the Light look (334-polish-light-look) | Schematic | 1920x1080 | pass | - | 2 |
| Live current paths in the Light look (339-live-current-paths-light) | Schematic | 1366x768 | pass | - | 1 |
| Duct runs: pick a duct in 3D, read the runs in it (1366x768) (34-duct-runs) | 3D | 1366x768 | fail | F-048, F-049 | 4 |
| Duct runs: pick a duct in 3D, read the runs in it (1366x768) (34-duct-runs) | 3D | 1920x1080 | fail | F-050, F-051 | 4 |
| High contrast: dark and light, schematic, live view, cabinet and preferences (340-high-contrast) | Appearance | 1366x768 | pass | - | 7 |
| High contrast: dark and light, schematic, live view, cabinet and preferences (340-high-contrast) | Appearance | 1920x1080 | pass | - | 7 |
| 3D view: metal finish on the plate and rails, and the switch back to flat colours (1920x1080) (341-3d-metal-finish-1920) | 3D | 1920x1080 | pass | - | 5 |
| 3D view: metal finish on the plate and rails, and the switch back to flat colours (1366x768) (341-3d-metal-finish) | 3D | 1366x768 | pass | - | 5 |
| 3D view: Build order steps from the plate to the wires (342-3d-build-order) | 3D | 1366x768 | pass | - | 9 |
| 3D view: Build order steps from the plate to the wires (342-3d-build-order) | 3D | 1920x1080 | pass | - | 9 |

## Files kept

Exports the run wrote, copied next to this report:

- `files/196-workpack-wiring-opening-cards-1366x768-qa_196_work_cards.pdf`
- `files/196-workpack-wiring-opening-cards-1920x1080-qa_196_work_cards.pdf`
- `files/218-workcards-cores-run-cable-1366x768-qa_218_work_cards.pdf`
- `files/218-workcards-cores-run-cable-1920x1080-qa_218_work_cards.pdf`
- `files/230-workpack-out-of-date-after-cooler-layout-1366x768-qa_230_work_cards_again.pdf`
- `files/230-workpack-out-of-date-after-cooler-layout-1366x768-qa_230_work_cards.pdf`
- `files/300-workpack-cutouts-first-1366x768-qa_300_work_cards.pdf`
- `files/300-workpack-cutouts-first-1920x1080-qa_300_work_cards.pdf`

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Layout | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1901-prefs-interface-200-1920x1080-03-finding-1.png |
| F-002 | S4 | Layout | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1901-prefs-interface-200-1920x1080-05-finding-2.png |
| F-003 | S4 | Layout | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1902-small-window-dialogs-1366x768-03-finding-3.png |
| F-004 | S3 | 3D | 1366x768 | `Through the shell` not on screen | shots/19691-3d-heat-shell-result-1366x768-01-finding-4.png |
| F-005 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/200-3d-vents-card-with-grille-1366x768-03-finding-5.png |
| F-006 | S4 | Heat | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/2006-heat-no-inside-stored-1366x768-04-finding-6.png |
| F-007 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/201-3d-vents-small-grille-sentence-1366x768-02-finding-7.png |
| F-008 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/202-3d-vents-device-at-its-limit-1366x768-02-finding-8.png |
| F-009 | S4 | Learning | 1366x768 | 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/21-learning-suite-1366x768-02-finding-9.png |
| F-010 | S4 | Learning | 1366x768 | 8 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/21-learning-suite-1366x768-04-finding-10.png |
| F-011 | S4 | Learning | 1366x768 | 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/21-learning-suite-1366x768-06-finding-11.png |
| F-012 | S4 | Learning | 1366x768 | 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/21-learning-suite-1366x768-08-finding-12.png |
| F-013 | S4 | Learning | 1366x768 | 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/21-learning-suite-1366x768-10-finding-13.png |
| F-014 | S4 | Learning | 1366x768 | 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/21-learning-suite-1366x768-12-finding-14.png |
| F-015 | S4 | Learning | 1366x768 | 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/21-learning-suite-1366x768-14-finding-15.png |
| F-016 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/215-whatif-leaves-heat-panel-1366x768-02-finding-16.png |
| F-017 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/215-whatif-leaves-heat-panel-1366x768-05-finding-17.png |
| F-018 | S4 | 3D | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/215-whatif-leaves-heat-panel-1920x1080-02-finding-18.png |
| F-019 | S4 | 3D | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/215-whatif-leaves-heat-panel-1920x1080-05-finding-19.png |
| F-020 | S4 | Cabinet | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/221-emc-fixit-preview-light-1366x768-02-finding-20.png |
| F-021 | S4 | Cabinet | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/221-emc-fixit-preview-light-1366x768-05-finding-21.png |
| F-022 | S4 | Cabinet | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/221-emc-fixit-preview-light-1920x1080-02-finding-22.png |
| F-023 | S4 | Cabinet | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/221-emc-fixit-preview-light-1920x1080-05-finding-23.png |
| F-024 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/230-3d-vents-grilles-add-up-1366x768-02-finding-24.png |
| F-025 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/231-3d-vents-at-its-limit-wording-1366x768-02-finding-25.png |
| F-026 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/232-3d-vents-just-over-1366x768-02-finding-26.png |
| F-027 | S4 | 3D | 1280x688 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/250-3d-heat-strip-room-short-window-1280x688-03-finding-27.png |
| F-028 | S3 | 3D | 1280x688 | step failed: click_text Streamlines | shots/270-3d-heat-strip-two-layer-rows-short-window-1280x688-02-finding-28.png |
| F-029 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/270-3d-heat-strip-two-layer-rows-short-window-1366x768-03-finding-29.png |
| F-030 | S3 | 3D | 1366x768 | `Ground grid` not on screen | shots/2910-3d-ground-grid-1366x768-02-finding-30.png |
| F-031 | S3 | 3D | 1366x768 | step failed: click_text "Ground grid" | shots/2910-3d-ground-grid-1366x768-04-finding-31.png |
| F-032 | S3 | 3D | 1920x1080 | `Ground grid` not on screen | shots/2910-3d-ground-grid-1920x1080-02-finding-32.png |
| F-033 | S3 | 3D | 1920x1080 | step failed: click_text "Ground grid" | shots/2910-3d-ground-grid-1920x1080-04-finding-33.png |
| F-034 | S3 | 3D | 1366x768 | `Render quality` not on screen | shots/2911-3d-settings-page-1366x768-01-finding-34.png |
| F-035 | S3 | 3D | 1366x768 | `Lens` not on screen | shots/2911-3d-settings-page-1366x768-02-finding-35.png |
| F-036 | S3 | 3D | 1366x768 | `First view` not on screen | shots/2911-3d-settings-page-1366x768-03-finding-36.png |
| F-037 | S3 | 3D | 1366x768 | `Measurements in` not on screen | shots/2911-3d-settings-page-1366x768-04-finding-37.png |
| F-038 | S3 | 3D | 1366x768 | `On at start` not on screen | shots/2911-3d-settings-page-1366x768-05-finding-38.png |
| F-039 | S3 | 3D | 1366x768 | step failed: click_text Done | shots/2911-3d-settings-page-1366x768-07-finding-39.png |
| F-040 | S3 | 3D | 1920x1080 | `Render quality` not on screen | shots/2911-3d-settings-page-1920x1080-01-finding-40.png |
| F-041 | S3 | 3D | 1920x1080 | `Lens` not on screen | shots/2911-3d-settings-page-1920x1080-02-finding-41.png |
| F-042 | S3 | 3D | 1920x1080 | `First view` not on screen | shots/2911-3d-settings-page-1920x1080-03-finding-42.png |
| F-043 | S3 | 3D | 1920x1080 | `Measurements in` not on screen | shots/2911-3d-settings-page-1920x1080-04-finding-43.png |
| F-044 | S3 | 3D | 1920x1080 | `On at start` not on screen | shots/2911-3d-settings-page-1920x1080-05-finding-44.png |
| F-045 | S3 | 3D | 1920x1080 | step failed: click_text Done | shots/2911-3d-settings-page-1920x1080-07-finding-45.png |
| F-046 | S3 | 3D | 1366x768 | step failed: click_text "4   682 mm" | shots/31-cable-runs-3d-1366x768-04-finding-46.png |
| F-047 | S3 | 3D | 1920x1080 | step failed: click_text "4   682 mm" | shots/31-cable-runs-3d-1920x1080-04-finding-47.png |
| F-048 | S3 | 3D | 1366x768 | `Duct runs` not on screen | shots/34-duct-runs-1366x768-03-finding-48.png |
| F-049 | S3 | 3D | 1366x768 | `runs,` not on screen | shots/34-duct-runs-1366x768-04-finding-49.png |
| F-050 | S3 | 3D | 1920x1080 | `Duct runs` not on screen | shots/34-duct-runs-1920x1080-03-finding-50.png |
| F-051 | S3 | 3D | 1920x1080 | `runs,` not on screen | shots/34-duct-runs-1920x1080-04-finding-51.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1901-prefs-interface-200` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `shot preferences-100`
10. `click_text "200%"`
11. `wait 12`
12. `shot preferences-200-refit`
13. `expect "Interface size"`
14. `expect_enabled Done`
15. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Pages' over 'Expand'

![F-001](shots/1901-prefs-interface-200-1920x1080-03-finding-1.png)

### F-002 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1901-prefs-interface-200` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `shot preferences-100`
10. `click_text "200%"`
11. `wait 12`
12. `shot preferences-200-refit`
13. `expect "Interface size"`
14. `expect_enabled Done`
15. `check_layout`
16. `click_text Done`
17. `wait 10`
18. `shot status-bar-200`
19. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Pages' over 'Expand'

![F-002](shots/1901-prefs-interface-200-1920x1080-05-finding-2.png)

### F-003 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1902-small-window-dialogs` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+a`
4. `key Delete`
5. `wait 10`
6. `key ctrl+n`
7. `wait 10`
8. `shot save-changes-large`
9. `resize 380 240`
10. `wait 12`
11. `shot save-changes-380x240`
12. `expect_enabled "Cancel"`
13. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cable' over 'Undo'; 'Autopilot' over 'Expand'

![F-003](shots/1902-small-window-dialogs-1366x768-03-finding-3.png)

### F-004 S3 `Through the shell` not on screen

Scenario `19691-3d-heat-shell-result` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait 10`
9. `click_text Auto #1`
10. `wait 10`
11. `try click_text Cancel`
12. `wait 30`
13. `click_text "Settings for the next run"`
14. `wait 10`
15. `click_text Quick`
16. `wait 10`
17. `click_text Simulate #2`
18. `wait_s 120`
19. `scroll 1150 600 -400`
20. `wait 20`
21. `click_text "Cabinet shell"`
22. `wait 20`
23. `scroll 1150 600 -600`
24. `wait 20`
25. `expect "Through the shell"`

- Expected: a control or text containing `Through the shell`
- Saw: not found in the widget tree

![F-004](shots/19691-3d-heat-shell-result-1366x768-01-finding-4.png)

### F-005 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `200-3d-vents-card-with-grille` at 1366x768. Kind: layout-maybe.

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
14. `wait_s 45`
15. `expect "Cooling selection proposes"`
16. `shot 01-before-grille`
17. `click_text "Add opening"`
18. `wait 10`
19. `click_text "Grille, high on the right wall"`
20. `wait 20`
21. `wait_s 200`
22. `expect_not "A run is going on the openings"`
23. `expect "Grille, in the right wall"`
24. `expect "Cooling selection proposes"`
25. `expect_not "too small for this flow"`
26. `expect_not "A grille of about"`
27. `shot 02-grille-then-card`
28. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-005](shots/200-3d-vents-card-with-grille-1366x768-03-finding-5.png)

### F-006 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `2006-heat-no-inside-stored` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-no-inside.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `shot cabinet-start`
6. `click_text "Plate setup"`
7. `wait 20`
8. `shot cabinet-inside-and-door`
9. `check_layout`
10. `click_text 3D #1`
11. `wait 30`
12. `click_text Heat #1`
13. `wait 20`
14. `try click_text Cancel`
15. `wait_s 5`
16. `try click_text Cancel`
17. `wait 20`
18. `click_text "Settings for the next run"`
19. `wait 10`
20. `click_text Quick`
21. `wait_s 3`
22. `click_text Simulate #2`
23. `wait_s 150`
24. `expect "(estimate)"`
25. `shot heat-plate-size-estimate`
26. `expect_not "enclosure interior (width, height, depth) is not set"`
27. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Off' over ''

![F-006](shots/2006-heat-no-inside-stored-1366x768-04-finding-6.png)

### F-007 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `201-3d-vents-small-grille-sentence` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-vents-small-grille.novo`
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
14. `wait_s 150`
15. `expect_not "A run is going on the openings"`
16. `expect "Cooling selection proposes"`
17. `expect "A grille of about"`
18. `expect "too small for this flow"`
19. `shot 01-small-grille-card`
20. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-007](shots/201-3d-vents-small-grille-sentence-1366x768-02-finding-7.png)

### F-008 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `202-3d-vents-device-at-its-limit` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-vents-at-limit.novo`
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
13. `wait 20`
14. `click_text "Settings for the next run"`
15. `wait 10`
16. `click_text Quick`
17. `wait 10`
18. `click_text Simulate #2`
19. `wait_s 170`
20. `expect_not "A run is going on the openings"`
21. `shot 01-at-its-limit`
22. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-008](shots/202-3d-vents-device-at-its-limit-1366x768-02-finding-8.png)

### F-009 S4 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `21-learning-suite` at 1366x768. Kind: layout-maybe.

Steps:

1. `click_text "Learn…"`
2. `wait 15`
3. `shot suite-home`
4. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Panel builder'; 'New project' over 'Project lead'; 'Open project…' over 'From loops to a machine'; 'Open example' over 'Start here'; 'Open example' over 'Circuits'

![F-009](shots/21-learning-suite-1366x768-02-finding-9.png)

### F-010 S4 8 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `21-learning-suite` at 1366x768. Kind: layout-maybe.

Steps:

1. `click_text "Learn…"`
2. `wait 15`
3. `shot suite-home`
4. `check_layout`
5. `text motor`
6. `wait 8`
7. `shot suite-search`
8. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Panel builder'; 'New project' over 'Project lead'; 'Open project…' over 'From loops to a machine'; 'Open example' over 'Start here'; 'Open example' over 'Circuits'

![F-010](shots/21-learning-suite-1366x768-04-finding-10.png)

### F-011 S4 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `21-learning-suite` at 1366x768. Kind: layout-maybe.

Steps:

1. `click_text "Learn…"`
2. `wait 15`
3. `shot suite-home`
4. `check_layout`
5. `text motor`
6. `wait 8`
7. `shot suite-search`
8. `check_layout`
9. `click_text "Clear search and level"`
10. `wait 6`
11. `click_text "First hour" #1`
12. `wait 10`
13. `shot suite-path`
14. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Panel builder'; 'New project' over 'Project lead'; 'Open project…' over 'From loops to a machine'; 'Open example' over 'Start here'; 'Open example' over 'Circuits'

![F-011](shots/21-learning-suite-1366x768-06-finding-11.png)

### F-012 S4 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `21-learning-suite` at 1366x768. Kind: layout-maybe.

Steps:

1. `click_text "Learn…"`
2. `wait 15`
3. `shot suite-home`
4. `check_layout`
5. `text motor`
6. `wait 8`
7. `shot suite-search`
8. `check_layout`
9. `click_text "Clear search and level"`
10. `wait 6`
11. `click_text "First hour" #1`
12. `wait 10`
13. `shot suite-path`
14. `check_layout`
15. `click_text "Home" #1`
16. `wait 6`
17. `click_text "Cabinet and panel building" #1`
18. `wait 10`
19. `shot suite-topic`
20. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Panel builder'; 'New project' over 'Project lead'; 'Open project…' over 'From loops to a machine'; 'Open example' over 'Start here'; 'Open example' over 'Circuits'

![F-012](shots/21-learning-suite-1366x768-08-finding-12.png)

### F-013 S4 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `21-learning-suite` at 1366x768. Kind: layout-maybe.

Steps:

1. `click_text "Learn…"`
2. `wait 15`
3. `shot suite-home`
4. `check_layout`
5. `text motor`
6. `wait 8`
7. `shot suite-search`
8. `check_layout`
9. `click_text "Clear search and level"`
10. `wait 6`
11. `click_text "First hour" #1`
12. `wait 10`
13. `shot suite-path`
14. `check_layout`
15. `click_text "Home" #1`
16. `wait 6`
17. `click_text "Cabinet and panel building" #1`
18. `wait 10`
19. `shot suite-topic`
20. `check_layout`
21. `click_text "Advanced"`
22. `wait 8`
23. `shot suite-level-advanced`
24. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Panel builder'; 'New project' over 'Project lead'; 'Open project…' over 'From loops to a machine'; 'Open example' over 'Start here'; 'Open example' over 'Circuits'

![F-013](shots/21-learning-suite-1366x768-10-finding-13.png)

### F-014 S4 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `21-learning-suite` at 1366x768. Kind: layout-maybe.

Steps:

1. `click_text "Learn…"`
2. `wait 15`
3. `shot suite-home`
4. `check_layout`
5. `text motor`
6. `wait 8`
7. `shot suite-search`
8. `check_layout`
9. `click_text "Clear search and level"`
10. `wait 6`
11. `click_text "First hour" #1`
12. `wait 10`
13. `shot suite-path`
14. `check_layout`
15. `click_text "Home" #1`
16. `wait 6`
17. `click_text "Cabinet and panel building" #1`
18. `wait 10`
19. `shot suite-topic`
20. `check_layout`
21. `click_text "Advanced"`
22. `wait 8`
23. `shot suite-level-advanced`
24. `check_layout`
25. `click_text "All levels"`
26. `wait 6`
27. `key Escape`
28. `key Escape`
29. `wait 6`
30. `key ctrl+k`
31. `wait 6`
32. `text preferences`
33. `wait 8`
34. `key Enter`
35. `wait 10`
36. `click_text Light`
37. `wait 10`
38. `key Escape`
39. `wait 6`
40. `click_text "Learn…"`
41. `wait 15`
42. `shot suite-home-light`
43. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Panel builder'; 'New project' over 'Project lead'; 'Open project…' over 'From loops to a machine'; 'Open example' over 'Start here'; 'Open example' over 'Circuits'

![F-014](shots/21-learning-suite-1366x768-12-finding-14.png)

### F-015 S4 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `21-learning-suite` at 1366x768. Kind: layout-maybe.

Steps:

1. `click_text "Learn…"`
2. `wait 15`
3. `shot suite-home`
4. `check_layout`
5. `text motor`
6. `wait 8`
7. `shot suite-search`
8. `check_layout`
9. `click_text "Clear search and level"`
10. `wait 6`
11. `click_text "First hour" #1`
12. `wait 10`
13. `shot suite-path`
14. `check_layout`
15. `click_text "Home" #1`
16. `wait 6`
17. `click_text "Cabinet and panel building" #1`
18. `wait 10`
19. `shot suite-topic`
20. `check_layout`
21. `click_text "Advanced"`
22. `wait 8`
23. `shot suite-level-advanced`
24. `check_layout`
25. `click_text "All levels"`
26. `wait 6`
27. `key Escape`
28. `key Escape`
29. `wait 6`
30. `key ctrl+k`
31. `wait 6`
32. `text preferences`
33. `wait 8`
34. `key Enter`
35. `wait 10`
36. `click_text Light`
37. `wait 10`
38. `key Escape`
39. `wait 6`
40. `click_text "Learn…"`
41. `wait 15`
42. `shot suite-home-light`
43. `check_layout`
44. `click_text "Panel builder" #1`
45. `wait 10`
46. `shot suite-path-light`
47. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Panel builder'; 'New project' over 'Project lead'; 'Open project…' over 'From loops to a machine'; 'Open example' over 'Start here'; 'Open example' over 'Circuits'

![F-015](shots/21-learning-suite-1366x768-14-finding-15.png)

### F-016 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `215-whatif-leaves-heat-panel` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `key ctrl+k`
8. `wait 6`
9. `text cooling what-if`
10. `wait 8`
11. `key Enter`
12. `wait 20`
13. `expect "Cooling what-if"`
14. `click_text "Try the fixes"`
15. `wait_s 120`
16. `expect "Devices over limit"`
17. `shot list-beside-the-heat-panel`
18. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-016](shots/215-whatif-leaves-heat-panel-1366x768-02-finding-16.png)

### F-017 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `215-whatif-leaves-heat-panel` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `key ctrl+k`
8. `wait 6`
9. `text cooling what-if`
10. `wait 8`
11. `key Enter`
12. `wait 20`
13. `expect "Cooling what-if"`
14. `click_text "Try the fixes"`
15. `wait_s 120`
16. `expect "Devices over limit"`
17. `shot list-beside-the-heat-panel`
18. `check_layout`
19. `check_blank list-beside-the-heat-panel`
20. `click_text "Cancel" Button`
21. `wait 30`
22. `expect "Simulate"`
23. `shot heat-button-pressed`
24. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-017](shots/215-whatif-leaves-heat-panel-1366x768-05-finding-17.png)

### F-018 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `215-whatif-leaves-heat-panel` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `key ctrl+k`
8. `wait 6`
9. `text cooling what-if`
10. `wait 8`
11. `key Enter`
12. `wait 20`
13. `expect "Cooling what-if"`
14. `click_text "Try the fixes"`
15. `wait_s 120`
16. `expect "Devices over limit"`
17. `shot list-beside-the-heat-panel`
18. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Warning: Device off its rail's middle (a...' over 'Add opening'; 'Warning: Device off its rail's middle' over 'Add opening'

![F-018](shots/215-whatif-leaves-heat-panel-1920x1080-02-finding-18.png)

### F-019 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `215-whatif-leaves-heat-panel` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `key ctrl+k`
8. `wait 6`
9. `text cooling what-if`
10. `wait 8`
11. `key Enter`
12. `wait 20`
13. `expect "Cooling what-if"`
14. `click_text "Try the fixes"`
15. `wait_s 120`
16. `expect "Devices over limit"`
17. `shot list-beside-the-heat-panel`
18. `check_layout`
19. `check_blank list-beside-the-heat-panel`
20. `click_text "Cancel" Button`
21. `wait 30`
22. `expect "Simulate"`
23. `shot heat-button-pressed`
24. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Warning: Device off its rail's middle (a...' over 'Add opening'; 'Warning: Device off its rail's middle' over 'Add opening'; 'Warning: Device off its rail's middle (a...' over 'light powder coat'

![F-019](shots/215-whatif-leaves-heat-panel-1920x1080-05-finding-19.png)

### F-020 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `221-emc-fixit-preview-light` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet-bonding.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Light`
10. `wait 10`
11. `key Escape`
12. `wait 20`
13. `key ctrl+k`
14. `wait 6`
15. `text emc check`
16. `wait 8`
17. `key Enter`
18. `wait 30`
19. `scroll 360 400 -300`
20. `wait 10`
21. `click_text "Preview: Scrape the mounting area bare" #1`
22. `wait 10`
23. `expect "Clears EMC-11"`
24. `shot 01-preview-light`
25. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cabinet' over 'Close window'

![F-020](shots/221-emc-fixit-preview-light-1366x768-02-finding-20.png)

### F-021 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `221-emc-fixit-preview-light` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet-bonding.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Light`
10. `wait 10`
11. `key Escape`
12. `wait 20`
13. `key ctrl+k`
14. `wait 6`
15. `text emc check`
16. `wait 8`
17. `key Enter`
18. `wait 30`
19. `scroll 360 400 -300`
20. `wait 10`
21. `click_text "Preview: Scrape the mounting area bare" #1`
22. `wait 10`
23. `expect "Clears EMC-11"`
24. `shot 01-preview-light`
25. `check_layout`
26. `check_blank 01-preview-light`
27. `click_text Cancel`
28. `wait 10`
29. `expect_not "Preview on a copy of the project"`
30. `expect_not "Plate finish stated as bare"`
31. `shot 02-cancelled-light`
32. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cabinet' over 'Close window'

![F-021](shots/221-emc-fixit-preview-light-1366x768-05-finding-21.png)

### F-022 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `221-emc-fixit-preview-light` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet-bonding.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Light`
10. `wait 10`
11. `key Escape`
12. `wait 20`
13. `key ctrl+k`
14. `wait 6`
15. `text emc check`
16. `wait 8`
17. `key Enter`
18. `wait 30`
19. `scroll 360 400 -300`
20. `wait 10`
21. `click_text "Preview: Scrape the mounting area bare" #1`
22. `wait 10`
23. `expect "Clears EMC-11"`
24. `shot 01-preview-light`
25. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: ' New' over 'Run the EMC rules with the design checks'; 'Drawn wires (2)' over '-A1:AI1 to -B1:1: 68 of 100, high'

![F-022](shots/221-emc-fixit-preview-light-1920x1080-02-finding-22.png)

### F-023 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `221-emc-fixit-preview-light` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet-bonding.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Light`
10. `wait 10`
11. `key Escape`
12. `wait 20`
13. `key ctrl+k`
14. `wait 6`
15. `text emc check`
16. `wait 8`
17. `key Enter`
18. `wait 30`
19. `scroll 360 400 -300`
20. `wait 10`
21. `click_text "Preview: Scrape the mounting area bare" #1`
22. `wait 10`
23. `expect "Clears EMC-11"`
24. `shot 01-preview-light`
25. `check_layout`
26. `check_blank 01-preview-light`
27. `click_text Cancel`
28. `wait 10`
29. `expect_not "Preview on a copy of the project"`
30. `expect_not "Plate finish stated as bare"`
31. `shot 02-cancelled-light`
32. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: ' New' over 'Run the EMC rules with the design checks'

![F-023](shots/221-emc-fixit-preview-light-1920x1080-05-finding-23.png)

### F-024 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `230-3d-vents-grilles-add-up` at 1366x768. Kind: layout-maybe.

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
14. `wait_s 150`
15. `expect_not "A run is going on the openings"`
16. `expect "Cooling selection proposes"`
17. `expect_not "too small for this flow"`
18. `expect_not "A grille of about"`
19. `shot 01-four-grilles-card`
20. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-024](shots/230-3d-vents-grilles-add-up-1366x768-02-finding-24.png)

### F-025 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `231-3d-vents-at-its-limit-wording` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-vents-at-limit.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait 10`
9. `click_text Auto #1`
10. `wait 10`
11. `try click_text Cancel`
12. `wait 10`
13. `click_text "Settings for the next run"`
14. `wait 10`
15. `click_text Quick`
16. `wait 10`
17. `click_text Simulate #2`
18. `wait_s 170`
19. `expect_not "A run is going on the openings"`
20. `shot 01-at-its-limit`
21. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-025](shots/231-3d-vents-at-its-limit-wording-1366x768-02-finding-25.png)

### F-026 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `232-3d-vents-just-over` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-vents-just-over.novo`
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
15. `wait 30`
16. `try click_text Cancel`
17. `wait 20`
18. `click_text "Settings for the next run"`
19. `wait 10`
20. `click_text Quick`
21. `wait 10`
22. `click_text Simulate #2`
23. `wait_s 170`
24. `expect_not "A run is going on the openings"`
25. `shot 01-at-its-limit`
26. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-026](shots/232-3d-vents-just-over-1366x768-02-finding-26.png)

### F-027 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `250-3d-heat-strip-room-short-window` at 1280x688. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `shot 01-before-first-run`
8. `click_text Cancel`
9. `wait 10`
10. `click_text "Settings for the next run"`
11. `wait 10`
12. `click_text Quick`
13. `wait 10`
14. `click_text Simulate #2`
15. `wait_s 60`
16. `shot 02-after-first-result`
17. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Off' over ''

![F-027](shots/250-3d-heat-strip-room-short-window-1280x688-03-finding-27.png)

### F-028 S3 step failed: click_text Streamlines

Scenario `270-3d-heat-strip-two-layer-rows-short-window` at 1280x688. Kind: step.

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
21. `wait_s 60`
22. `shot 01-first-result`
23. `click_text Off #1`
24. `click_text Streamlines`

- Expected: the step runs
- Saw: no enabled widget labelled `Streamlines` (match 1)

![F-028](shots/270-3d-heat-strip-two-layer-rows-short-window-1280x688-02-finding-28.png)

### F-029 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `270-3d-heat-strip-two-layer-rows-short-window` at 1366x768. Kind: layout-maybe.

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
21. `wait_s 60`
22. `shot 01-first-result`
23. `click_text Off #1`
24. `click_text Streamlines`
25. `wait 10`
26. `click_text Shell`
27. `wait 10`
28. `click_text Off`
29. `click_text "Carried by air"`
30. `wait 10`
31. `click_text Devices`
32. `wait 20`
33. `shot 02-four-layers-on`
34. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Lines' over 'Hide'

![F-029](shots/270-3d-heat-strip-two-layer-rows-short-window-1366x768-03-finding-29.png)

### F-030 S3 `Ground grid` not on screen

Scenario `2910-3d-ground-grid` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 40`
5. `shot grid-on`
6. `check_layout`
7. `click_text Layers #1`
8. `wait 20`
9. `expect "Ground grid"`

- Expected: a control or text containing `Ground grid`
- Saw: not found in the widget tree

![F-030](shots/2910-3d-ground-grid-1366x768-02-finding-30.png)

### F-031 S3 step failed: click_text "Ground grid"

Scenario `2910-3d-ground-grid` at 1366x768. Kind: step.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 40`
5. `shot grid-on`
6. `check_layout`
7. `click_text Layers #1`
8. `wait 20`
9. `expect "Ground grid"`
10. `shot layers`
11. `check_layout`
12. `click_text "Ground grid"`

- Expected: the step runs
- Saw: no enabled widget labelled `Ground grid` (match 1)

![F-031](shots/2910-3d-ground-grid-1366x768-04-finding-31.png)

### F-032 S3 `Ground grid` not on screen

Scenario `2910-3d-ground-grid` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 40`
5. `shot grid-on`
6. `check_layout`
7. `click_text Layers #1`
8. `wait 20`
9. `expect "Ground grid"`

- Expected: a control or text containing `Ground grid`
- Saw: not found in the widget tree

![F-032](shots/2910-3d-ground-grid-1920x1080-02-finding-32.png)

### F-033 S3 step failed: click_text "Ground grid"

Scenario `2910-3d-ground-grid` at 1920x1080. Kind: step.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 40`
5. `shot grid-on`
6. `check_layout`
7. `click_text Layers #1`
8. `wait 20`
9. `expect "Ground grid"`
10. `shot layers`
11. `check_layout`
12. `click_text "Ground grid"`

- Expected: the step runs
- Saw: no enabled widget labelled `Ground grid` (match 1)

![F-033](shots/2910-3d-ground-grid-1920x1080-04-finding-33.png)

### F-034 S3 `Render quality` not on screen

Scenario `2911-3d-settings-page` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text 3d view settings`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `expect "Render quality"`

- Expected: a control or text containing `Render quality`
- Saw: not found in the widget tree

![F-034](shots/2911-3d-settings-page-1366x768-01-finding-34.png)

### F-035 S3 `Lens` not on screen

Scenario `2911-3d-settings-page` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text 3d view settings`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `expect "Render quality"`
10. `expect "Lens"`

- Expected: a control or text containing `Lens`
- Saw: not found in the widget tree

![F-035](shots/2911-3d-settings-page-1366x768-02-finding-35.png)

### F-036 S3 `First view` not on screen

Scenario `2911-3d-settings-page` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text 3d view settings`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `expect "Render quality"`
10. `expect "Lens"`
11. `expect "First view"`

- Expected: a control or text containing `First view`
- Saw: not found in the widget tree

![F-036](shots/2911-3d-settings-page-1366x768-03-finding-36.png)

### F-037 S3 `Measurements in` not on screen

Scenario `2911-3d-settings-page` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text 3d view settings`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `expect "Render quality"`
10. `expect "Lens"`
11. `expect "First view"`
12. `expect "Measurements in"`

- Expected: a control or text containing `Measurements in`
- Saw: not found in the widget tree

![F-037](shots/2911-3d-settings-page-1366x768-04-finding-37.png)

### F-038 S3 `On at start` not on screen

Scenario `2911-3d-settings-page` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text 3d view settings`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `expect "Render quality"`
10. `expect "Lens"`
11. `expect "First view"`
12. `expect "Measurements in"`
13. `expect "On at start"`

- Expected: a control or text containing `On at start`
- Saw: not found in the widget tree

![F-038](shots/2911-3d-settings-page-1366x768-05-finding-38.png)

### F-039 S3 step failed: click_text Done

Scenario `2911-3d-settings-page` at 1366x768. Kind: step.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text 3d view settings`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `expect "Render quality"`
10. `expect "Lens"`
11. `expect "First view"`
12. `expect "Measurements in"`
13. `expect "On at start"`
14. `shot page`
15. `check_layout`
16. `check_text`
17. `click_text in #1`
18. `wait 10`
19. `click_text Done`

- Expected: the step runs
- Saw: no enabled widget labelled `Done` (match 1)

![F-039](shots/2911-3d-settings-page-1366x768-07-finding-39.png)

### F-040 S3 `Render quality` not on screen

Scenario `2911-3d-settings-page` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text 3d view settings`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `expect "Render quality"`

- Expected: a control or text containing `Render quality`
- Saw: not found in the widget tree

![F-040](shots/2911-3d-settings-page-1920x1080-01-finding-40.png)

### F-041 S3 `Lens` not on screen

Scenario `2911-3d-settings-page` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text 3d view settings`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `expect "Render quality"`
10. `expect "Lens"`

- Expected: a control or text containing `Lens`
- Saw: not found in the widget tree

![F-041](shots/2911-3d-settings-page-1920x1080-02-finding-41.png)

### F-042 S3 `First view` not on screen

Scenario `2911-3d-settings-page` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text 3d view settings`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `expect "Render quality"`
10. `expect "Lens"`
11. `expect "First view"`

- Expected: a control or text containing `First view`
- Saw: not found in the widget tree

![F-042](shots/2911-3d-settings-page-1920x1080-03-finding-42.png)

### F-043 S3 `Measurements in` not on screen

Scenario `2911-3d-settings-page` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text 3d view settings`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `expect "Render quality"`
10. `expect "Lens"`
11. `expect "First view"`
12. `expect "Measurements in"`

- Expected: a control or text containing `Measurements in`
- Saw: not found in the widget tree

![F-043](shots/2911-3d-settings-page-1920x1080-04-finding-43.png)

### F-044 S3 `On at start` not on screen

Scenario `2911-3d-settings-page` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text 3d view settings`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `expect "Render quality"`
10. `expect "Lens"`
11. `expect "First view"`
12. `expect "Measurements in"`
13. `expect "On at start"`

- Expected: a control or text containing `On at start`
- Saw: not found in the widget tree

![F-044](shots/2911-3d-settings-page-1920x1080-05-finding-44.png)

### F-045 S3 step failed: click_text Done

Scenario `2911-3d-settings-page` at 1920x1080. Kind: step.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text 3d view settings`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `expect "Render quality"`
10. `expect "Lens"`
11. `expect "First view"`
12. `expect "Measurements in"`
13. `expect "On at start"`
14. `shot page`
15. `check_layout`
16. `check_text`
17. `click_text in #1`
18. `wait 10`
19. `click_text Done`

- Expected: the step runs
- Saw: no enabled widget labelled `Done` (match 1)

![F-045](shots/2911-3d-settings-page-1920x1080-07-finding-45.png)

### F-046 S3 step failed: click_text "4   682 mm"

Scenario `31-cable-runs-3d` at 1366x768. Kind: step.

Steps:

1. `key ctrl+k`
2. `wait 6`
3. `text open emc example`
4. `wait 8`
5. `key Enter`
6. `wait 30`
7. `click_text 3D #1`
8. `wait 40`
9. `key ctrl+k`
10. `wait 3`
11. `text wire runs`
12. `wait 4`
13. `key Enter`
14. `wait 40`
15. `shot wire-runs-list`
16. `expect "Wire runs"`
17. `click_text "=A1+CAB-U1:U"`
18. `wait 40`
19. `scroll 1200 560 -900`
20. `wait 5`
21. `shot run-card-core`
22. `expect "Select all cores of the cable"`
23. `expect "Not checked: how stiff this cable is"`
24. `click_text "Select all cores of the cable"`
25. `wait 60`
26. `shot cable-cores`
27. `expect "runs"`
28. `expect "Cable =A1+CAB-W2"`
29. `click_text "4   682 mm"`

- Expected: the step runs
- Saw: no enabled widget labelled `4   682 mm` (match 1)

![F-046](shots/31-cable-runs-3d-1366x768-04-finding-46.png)

### F-047 S3 step failed: click_text "4   682 mm"

Scenario `31-cable-runs-3d` at 1920x1080. Kind: step.

Steps:

1. `key ctrl+k`
2. `wait 6`
3. `text open emc example`
4. `wait 8`
5. `key Enter`
6. `wait 30`
7. `click_text 3D #1`
8. `wait 40`
9. `key ctrl+k`
10. `wait 3`
11. `text wire runs`
12. `wait 4`
13. `key Enter`
14. `wait 40`
15. `shot wire-runs-list`
16. `expect "Wire runs"`
17. `click_text "=A1+CAB-U1:U"`
18. `wait 40`
19. `scroll 1200 560 -900`
20. `wait 5`
21. `shot run-card-core`
22. `expect "Select all cores of the cable"`
23. `expect "Not checked: how stiff this cable is"`
24. `click_text "Select all cores of the cable"`
25. `wait 60`
26. `shot cable-cores`
27. `expect "runs"`
28. `expect "Cable =A1+CAB-W2"`
29. `click_text "4   682 mm"`

- Expected: the step runs
- Saw: no enabled widget labelled `4   682 mm` (match 1)

![F-047](shots/31-cable-runs-3d-1920x1080-04-finding-47.png)

### F-048 S3 `Duct runs` not on screen

Scenario `34-duct-runs` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `resize 1366 768`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `shot before`
8. `click 800 330`
9. `wait 60`
10. `shot duct-picked`
11. `expect "Duct runs"`

- Expected: a control or text containing `Duct runs`
- Saw: not found in the widget tree

![F-048](shots/34-duct-runs-1366x768-03-finding-48.png)

### F-049 S3 `runs,` not on screen

Scenario `34-duct-runs` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `resize 1366 768`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `shot before`
8. `click 800 330`
9. `wait 60`
10. `shot duct-picked`
11. `expect "Duct runs"`
12. `expect "runs,"`

- Expected: a control or text containing `runs,`
- Saw: not found in the widget tree

![F-049](shots/34-duct-runs-1366x768-04-finding-49.png)

### F-050 S3 `Duct runs` not on screen

Scenario `34-duct-runs` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `resize 1366 768`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `shot before`
8. `click 800 330`
9. `wait 60`
10. `shot duct-picked`
11. `expect "Duct runs"`

- Expected: a control or text containing `Duct runs`
- Saw: not found in the widget tree

![F-050](shots/34-duct-runs-1920x1080-03-finding-50.png)

### F-051 S3 `runs,` not on screen

Scenario `34-duct-runs` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `resize 1366 768`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `shot before`
8. `click 800 330`
9. `wait 60`
10. `shot duct-picked`
11. `expect "Duct runs"`
12. `expect "runs,"`

- Expected: a control or text containing `runs,`
- Saw: not found in the widget tree

![F-051](shots/34-duct-runs-1920x1080-04-finding-51.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
