# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 114 run(s): 92 passed, 22 failed; 87 finding(s) (35 blocking, S1 to S3).

Program: `/home/user/target-shared/debug/kopercad`, built 1796100644 (unix time), source at git 65dda09471.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| 3D view: a part picked in the Cabinet is framed when the 3D view opens (343-3d-fly-to-selection) | 3D | 1366x768 | pass | - | 2 |
| Duct runs: pick a duct in 3D, read the runs in it (1920x1080) (35-duct-runs-1920) | 3D | 1920x1080 | pass | - | 2 |
| Run card checks on a sized wire: tight corner, hot neighbour (1366x768) (36-run-card-checks-fixture) | 3D | 1366x768 | fail | F-001, F-002 | 5 |
| Run card checks on a sized wire: tight corner, hot neighbour (1366x768) (36-run-card-checks-fixture) | 3D | 1920x1080 | fail | F-003, F-004 | 5 |
| Ctrl+K PLC input card says it is symbols only (360-palette-plc-card-note) | Macros | 1366x768 | pass | - | 1 |
| Ctrl+K PLC input card says it is symbols only (360-palette-plc-card-note) | Macros | 1920x1080 | pass | - | 1 |
| 3D Cooling advice window sits beside the cabinet and a fan option shows its fan icon (365-3d-advice-window-beside-cabinet) | 3D | 1366x768 | pass | - | 2 |
| 3D Cooling advice window sits beside the cabinet and a fan option shows its fan icon (365-3d-advice-window-beside-cabinet) | 3D | 1920x1080 | pass | - | 2 |
| Run card checks on a sized wire: tight corner, hot neighbour (1920x1080) (37-run-card-checks-1920) | 3D | 1366x768 | fail | F-005, F-006 | 5 |
| Run card checks on a sized wire: tight corner, hot neighbour (1920x1080) (37-run-card-checks-1920) | 3D | 1920x1080 | fail | F-007, F-008 | 5 |
| Run card checks on a sized wire: tight corner, hot neighbour (1366x600, the foot of the card) (38-run-card-checks-1366x600) | 3D | 1366x768 | fail | F-009, F-010 | 5 |
| Run card checks on a sized wire: tight corner, hot neighbour (1366x600, the foot of the card) (38-run-card-checks-1366x600) | 3D | 1920x1080 | fail | F-011, F-012 | 5 |
| Cooling advice: after adding a pair, the 3D run is put next to the 2D prediction (380-3d-cooling-advice-2d-vs-3d-comparison) | 3D | 1366x768 | pass | - | 3 |
| Cooling advice: after adding a pair, the 3D run is put next to the 2D prediction (380-3d-cooling-advice-2d-vs-3d-comparison) | 3D | 1920x1080 | pass | - | 3 |
| Cabinet entry wall: the way out is drawn in 3D (1920x1080) (39-entry-wall-stub-1920) | 3D | 1366x768 | pass | - | 5 |
| Cabinet entry wall: the way out is drawn in 3D (1920x1080) (39-entry-wall-stub-1920) | 3D | 1920x1080 | pass | - | 5 |
| Cabinet entry wall: the way out is drawn in 3D (1366x768) (39-entry-wall-stub) | 3D | 1366x768 | pass | - | 5 |
| Cabinet entry wall: the way out is drawn in 3D (1366x768) (39-entry-wall-stub) | 3D | 1920x1080 | pass | - | 5 |
| 3D view: first-time walk (open, navigate, layers, dimensions, clearance, section, door, saved views) (40-3d-walk) | 3D | 1366x768 | pass | - | 7 |
| 3D view: first-time walk (open, navigate, layers, dimensions, clearance, section, door, saved views) (40-3d-walk) | 3D | 1920x1080 | pass | - | 7 |
| Cooling what-if: conditions, ranked fixes with a before and after table, 3D preview, apply (400-3d-cooling-whatif) | 3D | 1366x768 | pass | - | 6 |
| Cooling what-if: conditions, ranked fixes with a before and after table, 3D preview, apply (400-3d-cooling-whatif) | 3D | 1920x1080 | pass | F-013, F-014 | 8 |
| Cooling what-if in the Light look (401-3d-cooling-whatif-light) | 3D | 1366x768 | pass | - | 3 |
| Cooling what-if: a layout move previewed in 3D (403-3d-cooling-whatif-layout-preview) | 3D | 1366x768 | pass | F-015 | 4 |
| Cooling what-if folds to its title bar so the 3D preview is visible (404-3d-cooling-whatif-collapsed) | 3D | 1366x768 | pass | - | 2 |
| Cooling what-if: a fix with fans carries the fan note (405-3d-cooling-whatif-fan-note) | 3D | 1366x768 | pass | - | 1 |
| Cooling what-if: a fix with fans carries the fan note (405-3d-cooling-whatif-fan-note) | 3D | 1920x1080 | pass | F-016 | 2 |
| Cooling what-if: a layout move previewed in 3D (1920 layout) (406-3d-cooling-whatif-layout-preview-1920) | 3D | 1920x1080 | pass | F-017 | 4 |
| Cooling what-if: a fan fix names the devices beside its stream (407-3d-cooling-whatif-beside-stream) | 3D | 1366x768 | pass | - | 1 |
| Cooling what-if: a fan fix names the devices beside its stream (407-3d-cooling-whatif-beside-stream) | 3D | 1920x1080 | pass | F-018 | 2 |
| Cooling what-if: the beside-the-stream line in the Light look (408-3d-cooling-whatif-beside-stream-light) | 3D | 1366x768 | pass | - | 1 |
| 3D view: front view, select a device, dimensions and clearance zone (41-3d-select-clearance) | 3D | 1366x768 | fail | F-019 | 2 |
| Ctrl+K finds the drilling template and cut-out cards (door, cut-out, drill template) (41-palette-cutout-search) | Reports | 1366x768 | pass | - | 3 |
| Ctrl+K finds the drilling template and cut-out cards (door, cut-out, drill template) (41-palette-cutout-search) | Reports | 1920x1080 | pass | - | 3 |
| 3D view: Build order lights the plate at the start and the wires at the end (410-3d-build-order-plate-and-wires) | 3D | 1366x768 | pass | - | 4 |
| 3D view: Build order lights the plate at the start and the wires at the end (410-3d-build-order-plate-and-wires) | 3D | 1920x1080 | pass | - | 4 |
| 3D view: Heat panel, Simulate, verdict and pinned hot-spot labels (42-3d-heat) | 3D | 1366x768 | pass | - | 4 |
| 3D view: Heat panel, Simulate, verdict and pinned hot-spot labels (42-3d-heat) | 3D | 1920x1080 | pass | - | 4 |
| Schematic: EMC cable card previews its fix, Light theme, and Cancel changes nothing (1366x768) (420-emc-fixit-cable-card-preview-light) | Schematic | 1366x768 | fail | F-020, F-021 | 4 |
| Schematic: EMC cable card previews its fix, Light theme, and Cancel changes nothing (1920x1080) (421-emc-fixit-cable-card-preview-light-1920) | Schematic | 1920x1080 | fail | F-022 | 3 |
| 3D view: Open door frames the cabinet with the door open (43-3d-door) | 3D | 1366x768 | pass | - | 3 |
| 3D view: Open door frames the cabinet with the door open (43-3d-door) | 3D | 1920x1080 | pass | - | 3 |
| EMC fix-it: the route-another-duct preview in the Light theme (432-emc-fixit-route-another-duct-light) | Cabinet | 1366x768 | pass | F-023, F-024 | 4 |
| EMC fix-it: the route-another-duct preview in the Light theme (432-emc-fixit-route-another-duct-light) | Cabinet | 1920x1080 | pass | F-025, F-026 | 4 |
| 3D view: select a device, nudge, rotate, undo (44-3d-edit-device) | 3D | 1366x768 | fail | F-027, F-028 | 4 |
| Cooling selection (1366): finished run, proposal, balance, closed enclosure, scrolling, Cabinet panel (44-cooling-selection-1366) | Heat | 1366x768 | pass | - | 8 |
| Cooling selection (1920): finished run, proposal, balance, closed enclosure, scrolling, Cabinet panel (44-cooling-selection-1920) | Heat | 1920x1080 | pass | F-029 | 9 |
| EMC fix-it: the previewed fix drawn before and after in the 3D EMC view (440-emc-fixit-before-after-3d) | 3D | 1366x768 | pass | F-030, F-031 | 5 |
| EMC fix-it: the previewed fix drawn before and after in the 3D EMC view (440-emc-fixit-before-after-3d) | 3D | 1920x1080 | pass | - | 3 |
| EMC fix-it: before/after banner in the 3D EMC view, Light theme (442-emc-fixit-before-after-light) | 3D | 1366x768 | pass | F-032, F-033 | 4 |
| EMC fix-it: before/after banner in the 3D EMC view, Light theme (442-emc-fixit-before-after-light) | 3D | 1920x1080 | pass | - | 2 |
| EMC fix-it: a shield fix drawn before and after on the Shields layer in 3D (443-emc-fixit-before-after-shield-3d) | 3D | 1366x768 | pass | F-034, F-035 | 5 |
| EMC fix-it: a shield fix drawn before and after on the Shields layer in 3D (443-emc-fixit-before-after-shield-3d) | 3D | 1920x1080 | pass | - | 3 |
| 3D view: Measure from the toolbar, two points, the distance card (45-3d-measure) | 3D | 1366x768 | pass | - | 2 |
| EMC fix-it: the hard distance preview in the Light theme (452-emc-fixit-keep-clear-light) | Cabinet | 1366x768 | fail | F-036, F-037, F-038 | 5 |
| EMC fix-it: the hard distance preview in the Light theme (452-emc-fixit-keep-clear-light) | Cabinet | 1920x1080 | fail | F-039, F-040, F-041 | 5 |
| 3D view: section plane and hide / show all (46-3d-section-hide) | 3D | 1366x768 | pass | - | 3 |
| 3D view: section plane and hide / show all (46-3d-section-hide) | 3D | 1920x1080 | pass | - | 3 |
| EMC fix-it: the move-device preview in the Light theme (461-emc-fixit-move-device-light) | Cabinet | 1366x768 | fail | F-042, F-043, F-044 | 6 |
| EMC fix-it: the move-device preview in the Light theme (461-emc-fixit-move-device-light) | Cabinet | 1920x1080 | fail | F-045, F-046, F-047 | 6 |
| 3D view: Place a device list opens under the toolbar (47-3d-place-device) | 3D | 1366x768 | pass | - | 1 |
| EMC fix-it: the move-out-of-field preview in the Light theme (471-emc-fixit-move-out-of-field-light) | Cabinet | 1366x768 | fail | F-048, F-049, F-050 | 7 |
| EMC fix-it: the move-out-of-field preview in the Light theme (471-emc-fixit-move-out-of-field-light) | Cabinet | 1920x1080 | fail | F-051, F-052, F-053 | 7 |
| 3D view: select a device and duplicate it, then undo (48-3d-duplicate) | 3D | 1366x768 | pass | - | 2 |
| EMC door: the strap preview in the Light theme (481-emc-door-hinge-light) | Cabinet | 1366x768 | pass | F-054, F-055, F-056 | 7 |
| EMC door: the strap preview in the Light theme (481-emc-door-hinge-light) | Cabinet | 1920x1080 | pass | F-057, F-058, F-059 | 7 |
| 3D view: type a position, then drag a device across the plate, undo both (49-3d-position-drag) | 3D | 1366x768 | fail | F-060, F-061, F-062 | 6 |
| EMC design record: the Save buttons in the Light theme (491-emc-record-buttons-light) | Reports | 1366x768 | pass | F-063 | 2 |
| EMC design record: the Save buttons in the Light theme (491-emc-record-buttons-light) | Reports | 1920x1080 | pass | F-064 | 2 |
| 3D Heat: hold the colour range, then go back to Auto (50-3d-heat-scale) | 3D | 1366x768 | pass | - | 3 |
| 3D Heat: hold the colour range, then go back to Auto (50-3d-heat-scale) | 3D | 1920x1080 | pass | - | 3 |
| Work cards: cut-and-label strips for the wires, longest first with ferrule and marker (500-workpack-cut-strips) | 3D | 1366x768 | pass | - | 2 |
| Work cards: cut-and-label strips for the wires, longest first with ferrule and marker (500-workpack-cut-strips) | 3D | 1920x1080 | pass | - | 2 |
| 3D view at 1024 wide: the toolbar wraps and leaves the view cube clear (51-3d-narrow-toolbar) | 3D | 1024x768 | pass | - | 1 |
| 3D view: a maker model that came lying down is turned and the turn is kept (52-3d-model-turn) | 3D | 1366x768 | pass | - | 3 |
| Wire-it: run the wires one at a time, both ends and the path lit, ticks kept in the project (520-wire-it) | 3D | 1366x768 | pass | - | 5 |
| Wire-it: run the wires one at a time, both ends and the path lit, ticks kept in the project (520-wire-it) | 3D | 1920x1080 | pass | - | 5 |
| 3D view at 1920x1080: a maker model that came lying down is turned and the turn is kept (53-3d-model-turn-1920) | 3D | 1920x1080 | pass | - | 3 |
| Ctrl+K live view leads to the Live view; a lesson says where the replaced project went (54-palette-live-view) | Palette | 1366x768 | pass | - | 2 |
| Ctrl+K live view leads to the Live view; a lesson says where the replaced project went (54-palette-live-view) | Palette | 1920x1080 | pass | - | 2 |
| Cross-cabinet run: the Run card names the other cabinet (1366x768) (55-cable-cross-cabinet) | 3D | 1366x768 | fail | F-065, F-066 | 5 |
| Cross-cabinet run: the Run card names the other cabinet (1920x1080) (56-cable-cross-cabinet-1920) | 3D | 1920x1080 | fail | F-067, F-068 | 5 |
| 3D view: ducts are drawn slotted, zoomed to one duct, and the Layers toggle makes them solid (58-3d-slotted-ducts) | 3D | 1366x768 | pass | - | 5 |
| 3D view: ducts are drawn slotted, zoomed to one duct, and the Layers toggle makes them solid (59-3d-slotted-ducts-1920) | 3D | 1920x1080 | pass | - | 5 |
| Ctrl+K fingered ducts finds the Slotted ducts switch and turns it off and on in the 3D view (60-palette-slotted-ducts) | Palette | 1366x768 | pass | - | 3 |
| Ctrl+K fingered ducts finds the Slotted ducts switch and turns it off and on in the 3D view (60-palette-slotted-ducts) | Palette | 1920x1080 | pass | - | 3 |
| New project from the 3D workspace shows the schematic, not the greyed 3D tab (630-ctrl-n-from-3d-shows-schematic) | Workspaces | 1366x768 | fail | F-069, F-070 | 3 |
| New project from the 3D workspace shows the schematic, not the greyed 3D tab (630-ctrl-n-from-3d-shows-schematic) | Workspaces | 1920x1080 | fail | F-071, F-072 | 3 |
| 3D view: Move is off by default, so a plain drag cannot move a duct through the wall (637-3d-move-off-by-default) | 3D | 1366x768 | pass | - | 3 |
| Preferences > Cross references: how they show on screen and how strongly they fade (1366x768) (649-references-preferences) | Schematic | 1366x768 | pass | - | 2 |
| Preferences > Cross references: how they show on screen and how strongly they fade (1920x1080) (651-references-preferences-1920) | Schematic | 1920x1080 | pass | - | 2 |
| Icon gallery: the drawn icon set and the command table, dark and light (720-icon-gallery) | Layout | 1366x768 | pass | - | 6 |
| Icon gallery: the drawn icon set and the command table, dark and light (720-icon-gallery) | Layout | 1920x1080 | pass | - | 6 |
| App menu: two panes, search and keys, dark and light (721-app-menu) | Layout | 1366x768 | pass | F-073, F-074, F-075 | 10 |
| App menu: two panes, search and keys, dark and light (721-app-menu) | Layout | 1920x1080 | pass | F-076, F-077, F-078 | 10 |
| Top bar: workspace segment, undo and redo, page switcher, dark and light (722-top-bar) | Layout | 1366x768 | pass | - | 5 |
| Top bar: workspace segment, undo and redo, page switcher, dark and light (722-top-bar) | Layout | 1920x1080 | pass | - | 5 |
| App menu: grey rows say why, and a name match leads the search (723-app-menu-reasons) | Layout | 1366x768 | pass | F-079, F-080 | 4 |
| App menu: grey rows say why, and a name match leads the search (723-app-menu-reasons) | Layout | 1920x1080 | pass | F-081, F-082 | 4 |
| Top bar: Help button, What's new as an icon, workspace tooltip (724-top-bar-help) | Layout | 1366x768 | pass | - | 3 |
| Top bar: Help button, What's new as an icon, workspace tooltip (724-top-bar-help) | Layout | 1920x1080 | pass | - | 3 |
| 3D view stays framed when the Navigator opens (7381-3d-refit-after-dock) | Layout | 1366x768 | pass | - | 2 |
| 3D view stays framed when the Navigator opens (7381-3d-refit-after-dock) | Layout | 1920x1080 | pass | - | 2 |
| 3D toolbar stays clear of the view cube with the Navigator open (7382-3d-toolbar-clears-cube) | Layout | 1366x768 | pass | - | 1 |
| 3D toolbar stays clear of the view cube with the Navigator open (7382-3d-toolbar-clears-cube) | Layout | 1920x1080 | pass | - | 1 |
| Place palette: real symbols in categories, detail pane, keyboard and mouse (740-place-palette) | Schematic | 1366x768 | pass | - | 3 |
| Place palette: real symbols in categories, detail pane, keyboard and mouse (740-place-palette) | Schematic | 1920x1080 | pass | - | 3 |
| Command palette: icons, type chips, menu path chips and pinned tiles (741-command-palette-icons) | Layout | 1366x768 | pass | - | 2 |
| Command palette: icons, type chips, menu path chips and pinned tiles (741-command-palette-icons) | Layout | 1920x1080 | pass | - | 2 |
| App menu File pane: start tiles, recent projects, move-data tiles (7420-app-menu-file-pane) | Layout | 1366x768 | pass | F-083 | 3 |
| App menu File pane: start tiles, recent projects, move-data tiles (7420-app-menu-file-pane) | Layout | 1920x1080 | pass | F-084 | 3 |
| Help icons: the 3D Heat strip, Heat panel and Vents window carry no explanation text (7430-help-icons-3d-heat) | 3D | 1366x768 | pass | - | 4 |
| Help icons: the 3D Heat strip, Heat panel and Vents window carry no explanation text (7430-help-icons-3d-heat) | 3D | 1920x1080 | pass | - | 4 |
| Help icons: a long ? popup scrolls inside the window at 1366x768 (7433-help-popup-scroll-1366x768) | 3D | 1366x768 | fail | F-085, F-086, F-087 | 6 |

## Files kept

Exports the run wrote, copied next to this report:

- `files/500-workpack-cut-strips-1366x768-qa_500_work_cards.pdf`
- `files/500-workpack-cut-strips-1920x1080-qa_500_work_cards.pdf`
- `files/520-wire-it-1366x768-qa_520_wire-it_list.pdf`
- `files/520-wire-it-1920x1080-qa_520_wire-it_list.pdf`

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | 3D | 1366x768 | `Bend radius (model)` not on screen | shots/36-run-card-checks-fixture-1366x768-04-finding-1.png |
| F-002 | S3 | 3D | 1366x768 | `Heat (model)` not on screen | shots/36-run-card-checks-fixture-1366x768-05-finding-2.png |
| F-003 | S3 | 3D | 1920x1080 | `Bend radius (model)` not on screen | shots/36-run-card-checks-fixture-1920x1080-04-finding-3.png |
| F-004 | S3 | 3D | 1920x1080 | `Heat (model)` not on screen | shots/36-run-card-checks-fixture-1920x1080-05-finding-4.png |
| F-005 | S3 | 3D | 1366x768 | `Bend radius (model)` not on screen | shots/37-run-card-checks-1920-1366x768-04-finding-5.png |
| F-006 | S3 | 3D | 1366x768 | `Heat (model)` not on screen | shots/37-run-card-checks-1920-1366x768-05-finding-6.png |
| F-007 | S3 | 3D | 1920x1080 | `Bend radius (model)` not on screen | shots/37-run-card-checks-1920-1920x1080-04-finding-7.png |
| F-008 | S3 | 3D | 1920x1080 | `Heat (model)` not on screen | shots/37-run-card-checks-1920-1920x1080-05-finding-8.png |
| F-009 | S3 | 3D | 1366x768 | `Bend radius (model)` not on screen | shots/38-run-card-checks-1366x600-1366x768-04-finding-9.png |
| F-010 | S3 | 3D | 1366x768 | `Heat (model)` not on screen | shots/38-run-card-checks-1366x600-1366x768-05-finding-10.png |
| F-011 | S3 | 3D | 1920x1080 | `Bend radius (model)` not on screen | shots/38-run-card-checks-1366x600-1920x1080-04-finding-11.png |
| F-012 | S3 | 3D | 1920x1080 | `Heat (model)` not on screen | shots/38-run-card-checks-1366x600-1920x1080-05-finding-12.png |
| F-013 | S4 | 3D | 1920x1080 | 6 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/400-3d-cooling-whatif-1920x1080-03-finding-13.png |
| F-014 | S4 | 3D | 1920x1080 | 6 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/400-3d-cooling-whatif-1920x1080-06-finding-14.png |
| F-015 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/403-3d-cooling-whatif-layout-preview-1366x768-04-finding-15.png |
| F-016 | S4 | 3D | 1920x1080 | 6 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/405-3d-cooling-whatif-fan-note-1920x1080-02-finding-16.png |
| F-017 | S4 | 3D | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/406-3d-cooling-whatif-layout-preview-1920-1920x1080-04-finding-17.png |
| F-018 | S4 | 3D | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/407-3d-cooling-whatif-beside-stream-1920x1080-02-finding-18.png |
| F-019 | S3 | 3D | 1366x768 | `Space above` not on screen | shots/41-3d-select-clearance-1366x768-01-finding-19.png |
| F-020 | S3 | Schematic | 1366x768 | `Shield core added` not on screen | shots/420-emc-fixit-cable-card-preview-light-1366x768-01-finding-20.png |
| F-021 | S4 | Schematic | 1366x768 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/420-emc-fixit-cable-card-preview-light-1366x768-03-finding-21.png |
| F-022 | S3 | Schematic | 1920x1080 | `Shield core added` not on screen | shots/421-emc-fixit-cable-card-preview-light-1920-1920x1080-01-finding-22.png |
| F-023 | S4 | Cabinet | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/432-emc-fixit-route-another-duct-light-1366x768-02-finding-23.png |
| F-024 | S4 | Cabinet | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/432-emc-fixit-route-another-duct-light-1366x768-04-finding-24.png |
| F-025 | S4 | Cabinet | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/432-emc-fixit-route-another-duct-light-1920x1080-02-finding-25.png |
| F-026 | S4 | Cabinet | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/432-emc-fixit-route-another-duct-light-1920x1080-04-finding-26.png |
| F-027 | S3 | 3D | 1366x768 | `Space above` not on screen | shots/44-3d-edit-device-1366x768-01-finding-27.png |
| F-028 | S3 | 3D | 1366x768 | step failed: click_text Rotate | shots/44-3d-edit-device-1366x768-04-finding-28.png |
| F-029 | S4 | Heat | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/44-cooling-selection-1920-1920x1080-08-finding-29.png |
| F-030 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/440-emc-fixit-before-after-3d-1366x768-02-finding-30.png |
| F-031 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/440-emc-fixit-before-after-3d-1366x768-04-finding-31.png |
| F-032 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/442-emc-fixit-before-after-light-1366x768-02-finding-32.png |
| F-033 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/442-emc-fixit-before-after-light-1366x768-04-finding-33.png |
| F-034 | S4 | 3D | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/443-emc-fixit-before-after-shield-3d-1366x768-02-finding-34.png |
| F-035 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/443-emc-fixit-before-after-shield-3d-1366x768-04-finding-35.png |
| F-036 | S3 | Cabinet | 1366x768 | `edge to edge` not on screen | shots/452-emc-fixit-keep-clear-light-1366x768-01-finding-36.png |
| F-037 | S4 | Cabinet | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/452-emc-fixit-keep-clear-light-1366x768-03-finding-37.png |
| F-038 | S4 | Cabinet | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/452-emc-fixit-keep-clear-light-1366x768-05-finding-38.png |
| F-039 | S3 | Cabinet | 1920x1080 | `edge to edge` not on screen | shots/452-emc-fixit-keep-clear-light-1920x1080-01-finding-39.png |
| F-040 | S4 | Cabinet | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/452-emc-fixit-keep-clear-light-1920x1080-03-finding-40.png |
| F-041 | S4 | Cabinet | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/452-emc-fixit-keep-clear-light-1920x1080-05-finding-41.png |
| F-042 | S3 | Cabinet | 1366x768 | `not heat, airflow` not on screen | shots/461-emc-fixit-move-device-light-1366x768-01-finding-42.png |
| F-043 | S4 | Cabinet | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/461-emc-fixit-move-device-light-1366x768-03-finding-43.png |
| F-044 | S4 | Cabinet | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/461-emc-fixit-move-device-light-1366x768-05-finding-44.png |
| F-045 | S3 | Cabinet | 1920x1080 | `not heat, airflow` not on screen | shots/461-emc-fixit-move-device-light-1920x1080-01-finding-45.png |
| F-046 | S4 | Cabinet | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/461-emc-fixit-move-device-light-1920x1080-03-finding-46.png |
| F-047 | S4 | Cabinet | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/461-emc-fixit-move-device-light-1920x1080-05-finding-47.png |
| F-048 | S3 | Cabinet | 1366x768 | `modelled field there` not on screen | shots/471-emc-fixit-move-out-of-field-light-1366x768-02-finding-48.png |
| F-049 | S4 | Cabinet | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/471-emc-fixit-move-out-of-field-light-1366x768-04-finding-49.png |
| F-050 | S4 | Cabinet | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/471-emc-fixit-move-out-of-field-light-1366x768-06-finding-50.png |
| F-051 | S3 | Cabinet | 1920x1080 | `modelled field there` not on screen | shots/471-emc-fixit-move-out-of-field-light-1920x1080-02-finding-51.png |
| F-052 | S4 | Cabinet | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/471-emc-fixit-move-out-of-field-light-1920x1080-04-finding-52.png |
| F-053 | S4 | Cabinet | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/471-emc-fixit-move-out-of-field-light-1920x1080-06-finding-53.png |
| F-054 | S4 | Cabinet | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/481-emc-door-hinge-light-1366x768-03-finding-54.png |
| F-055 | S4 | Cabinet | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/481-emc-door-hinge-light-1366x768-05-finding-55.png |
| F-056 | S4 | Cabinet | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/481-emc-door-hinge-light-1366x768-07-finding-56.png |
| F-057 | S4 | Cabinet | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/481-emc-door-hinge-light-1920x1080-03-finding-57.png |
| F-058 | S4 | Cabinet | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/481-emc-door-hinge-light-1920x1080-05-finding-58.png |
| F-059 | S4 | Cabinet | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/481-emc-door-hinge-light-1920x1080-07-finding-59.png |
| F-060 | S3 | 3D | 1366x768 | `Top left from the plate` not on screen | shots/49-3d-position-drag-1366x768-01-finding-60.png |
| F-061 | S3 | 3D | 1366x768 | `150, 210 mm` not on screen | shots/49-3d-position-drag-1366x768-02-finding-61.png |
| F-062 | S3 | 3D | 1366x768 | `55, 210 mm` not on screen | shots/49-3d-position-drag-1366x768-05-finding-62.png |
| F-063 | S4 | Reports | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/491-emc-record-buttons-light-1366x768-02-finding-63.png |
| F-064 | S4 | Reports | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/491-emc-record-buttons-light-1920x1080-02-finding-64.png |
| F-065 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/55-cable-cross-cabinet-1366x768-02-finding-65.png |
| F-066 | S3 | 3D | 1366x768 | `other end is in` not on screen | shots/55-cable-cross-cabinet-1366x768-04-finding-66.png |
| F-067 | S4 | 3D | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/56-cable-cross-cabinet-1920-1920x1080-02-finding-67.png |
| F-068 | S3 | 3D | 1920x1080 | `other end is in` not on screen | shots/56-cable-cross-cabinet-1920-1920x1080-04-finding-68.png |
| F-069 | S3 | Workspaces | 1366x768 | `Set a mounting plate in the Cabinet` is on screen | shots/630-ctrl-n-from-3d-shows-schematic-1366x768-02-finding-69.png |
| F-070 | S3 | Workspaces | 1366x768 | `Press Q to place a symbol` not on screen | shots/630-ctrl-n-from-3d-shows-schematic-1366x768-03-finding-70.png |
| F-071 | S3 | Workspaces | 1920x1080 | `Set a mounting plate in the Cabinet` is on screen | shots/630-ctrl-n-from-3d-shows-schematic-1920x1080-02-finding-71.png |
| F-072 | S3 | Workspaces | 1920x1080 | `Press Q to place a symbol` not on screen | shots/630-ctrl-n-from-3d-shows-schematic-1920x1080-03-finding-72.png |
| F-073 | S4 | Layout | 1366x768 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/721-app-menu-1366x768-03-finding-73.png |
| F-074 | S4 | Layout | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/721-app-menu-1366x768-07-finding-74.png |
| F-075 | S4 | Layout | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/721-app-menu-1366x768-10-finding-75.png |
| F-076 | S4 | Layout | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/721-app-menu-1920x1080-03-finding-76.png |
| F-077 | S4 | Layout | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/721-app-menu-1920x1080-07-finding-77.png |
| F-078 | S4 | Layout | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/721-app-menu-1920x1080-10-finding-78.png |
| F-079 | S4 | Layout | 1366x768 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/723-app-menu-reasons-1366x768-02-finding-79.png |
| F-080 | S4 | Layout | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/723-app-menu-reasons-1366x768-04-finding-80.png |
| F-081 | S4 | Layout | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/723-app-menu-reasons-1920x1080-02-finding-81.png |
| F-082 | S4 | Layout | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/723-app-menu-reasons-1920x1080-04-finding-82.png |
| F-083 | S4 | Layout | 1366x768 | 6 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7420-app-menu-file-pane-1366x768-02-finding-83.png |
| F-084 | S4 | Layout | 1920x1080 | 14 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7420-app-menu-file-pane-1920x1080-02-finding-84.png |
| F-085 | S3 | 3D | 1366x768 | `Simulate solves the air flow` not on screen | shots/7433-help-popup-scroll-1366x768-1366x768-01-finding-85.png |
| F-086 | S3 | 3D | 1366x768 | `Enclosure temperatures are not yet validated` not on screen | shots/7433-help-popup-scroll-1366x768-1366x768-03-finding-86.png |
| F-087 | S3 | 3D | 1366x768 | `Started from the 2D estimate` not on screen | shots/7433-help-popup-scroll-1366x768-1366x768-05-finding-87.png |

### F-001 S3 `Bend radius (model)` not on screen

Scenario `36-run-card-checks-fixture` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cable-checks.novo`
2. `wait 20`
3. `resize 1366 768`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `key ctrl+k`
8. `wait 3`
9. `text wire runs`
10. `wait 4`
11. `key Enter`
12. `wait 40`
13. `click 1120 320`
14. `wait 60`
15. `shot card-top`
16. `click 1296 108`
17. `wait 40`
18. `shot front-view`
19. `scroll 1250 580 -600`
20. `wait 10`
21. `shot card-foot`
22. `expect "Bend radius (model)"`

- Expected: a control or text containing `Bend radius (model)`
- Saw: not found in the widget tree

![F-001](shots/36-run-card-checks-fixture-1366x768-04-finding-1.png)

### F-002 S3 `Heat (model)` not on screen

Scenario `36-run-card-checks-fixture` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cable-checks.novo`
2. `wait 20`
3. `resize 1366 768`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `key ctrl+k`
8. `wait 3`
9. `text wire runs`
10. `wait 4`
11. `key Enter`
12. `wait 40`
13. `click 1120 320`
14. `wait 60`
15. `shot card-top`
16. `click 1296 108`
17. `wait 40`
18. `shot front-view`
19. `scroll 1250 580 -600`
20. `wait 10`
21. `shot card-foot`
22. `expect "Bend radius (model)"`
23. `expect "Heat (model)"`

- Expected: a control or text containing `Heat (model)`
- Saw: not found in the widget tree

![F-002](shots/36-run-card-checks-fixture-1366x768-05-finding-2.png)

### F-003 S3 `Bend radius (model)` not on screen

Scenario `36-run-card-checks-fixture` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cable-checks.novo`
2. `wait 20`
3. `resize 1366 768`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `key ctrl+k`
8. `wait 3`
9. `text wire runs`
10. `wait 4`
11. `key Enter`
12. `wait 40`
13. `click 1120 320`
14. `wait 60`
15. `shot card-top`
16. `click 1296 108`
17. `wait 40`
18. `shot front-view`
19. `scroll 1250 580 -600`
20. `wait 10`
21. `shot card-foot`
22. `expect "Bend radius (model)"`

- Expected: a control or text containing `Bend radius (model)`
- Saw: not found in the widget tree

![F-003](shots/36-run-card-checks-fixture-1920x1080-04-finding-3.png)

### F-004 S3 `Heat (model)` not on screen

Scenario `36-run-card-checks-fixture` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cable-checks.novo`
2. `wait 20`
3. `resize 1366 768`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `key ctrl+k`
8. `wait 3`
9. `text wire runs`
10. `wait 4`
11. `key Enter`
12. `wait 40`
13. `click 1120 320`
14. `wait 60`
15. `shot card-top`
16. `click 1296 108`
17. `wait 40`
18. `shot front-view`
19. `scroll 1250 580 -600`
20. `wait 10`
21. `shot card-foot`
22. `expect "Bend radius (model)"`
23. `expect "Heat (model)"`

- Expected: a control or text containing `Heat (model)`
- Saw: not found in the widget tree

![F-004](shots/36-run-card-checks-fixture-1920x1080-05-finding-4.png)

### F-005 S3 `Bend radius (model)` not on screen

Scenario `37-run-card-checks-1920` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cable-checks.novo`
2. `wait 20`
3. `resize 1920 1080`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `key ctrl+k`
8. `wait 3`
9. `text wire runs`
10. `wait 4`
11. `key Enter`
12. `wait 40`
13. `click 1670 320`
14. `wait 60`
15. `shot card-top`
16. `click 1850 108`
17. `wait 40`
18. `shot front-view`
19. `scroll 1750 580 -600`
20. `wait 10`
21. `shot card-foot`
22. `expect "Bend radius (model)"`

- Expected: a control or text containing `Bend radius (model)`
- Saw: not found in the widget tree

![F-005](shots/37-run-card-checks-1920-1366x768-04-finding-5.png)

### F-006 S3 `Heat (model)` not on screen

Scenario `37-run-card-checks-1920` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cable-checks.novo`
2. `wait 20`
3. `resize 1920 1080`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `key ctrl+k`
8. `wait 3`
9. `text wire runs`
10. `wait 4`
11. `key Enter`
12. `wait 40`
13. `click 1670 320`
14. `wait 60`
15. `shot card-top`
16. `click 1850 108`
17. `wait 40`
18. `shot front-view`
19. `scroll 1750 580 -600`
20. `wait 10`
21. `shot card-foot`
22. `expect "Bend radius (model)"`
23. `expect "Heat (model)"`

- Expected: a control or text containing `Heat (model)`
- Saw: not found in the widget tree

![F-006](shots/37-run-card-checks-1920-1366x768-05-finding-6.png)

### F-007 S3 `Bend radius (model)` not on screen

Scenario `37-run-card-checks-1920` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cable-checks.novo`
2. `wait 20`
3. `resize 1920 1080`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `key ctrl+k`
8. `wait 3`
9. `text wire runs`
10. `wait 4`
11. `key Enter`
12. `wait 40`
13. `click 1670 320`
14. `wait 60`
15. `shot card-top`
16. `click 1850 108`
17. `wait 40`
18. `shot front-view`
19. `scroll 1750 580 -600`
20. `wait 10`
21. `shot card-foot`
22. `expect "Bend radius (model)"`

- Expected: a control or text containing `Bend radius (model)`
- Saw: not found in the widget tree

![F-007](shots/37-run-card-checks-1920-1920x1080-04-finding-7.png)

### F-008 S3 `Heat (model)` not on screen

Scenario `37-run-card-checks-1920` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cable-checks.novo`
2. `wait 20`
3. `resize 1920 1080`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `key ctrl+k`
8. `wait 3`
9. `text wire runs`
10. `wait 4`
11. `key Enter`
12. `wait 40`
13. `click 1670 320`
14. `wait 60`
15. `shot card-top`
16. `click 1850 108`
17. `wait 40`
18. `shot front-view`
19. `scroll 1750 580 -600`
20. `wait 10`
21. `shot card-foot`
22. `expect "Bend radius (model)"`
23. `expect "Heat (model)"`

- Expected: a control or text containing `Heat (model)`
- Saw: not found in the widget tree

![F-008](shots/37-run-card-checks-1920-1920x1080-05-finding-8.png)

### F-009 S3 `Bend radius (model)` not on screen

Scenario `38-run-card-checks-1366x600` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cable-checks.novo`
2. `wait 20`
3. `resize 1366 600`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `key ctrl+k`
8. `wait 3`
9. `text wire runs`
10. `wait 4`
11. `key Enter`
12. `wait 40`
13. `click 1120 320`
14. `wait 60`
15. `shot card-top`
16. `click 1296 108`
17. `wait 40`
18. `shot front-view`
19. `scroll 1250 400 -800`
20. `wait 10`
21. `shot card-foot`
22. `expect "Bend radius (model)"`

- Expected: a control or text containing `Bend radius (model)`
- Saw: not found in the widget tree

![F-009](shots/38-run-card-checks-1366x600-1366x768-04-finding-9.png)

### F-010 S3 `Heat (model)` not on screen

Scenario `38-run-card-checks-1366x600` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cable-checks.novo`
2. `wait 20`
3. `resize 1366 600`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `key ctrl+k`
8. `wait 3`
9. `text wire runs`
10. `wait 4`
11. `key Enter`
12. `wait 40`
13. `click 1120 320`
14. `wait 60`
15. `shot card-top`
16. `click 1296 108`
17. `wait 40`
18. `shot front-view`
19. `scroll 1250 400 -800`
20. `wait 10`
21. `shot card-foot`
22. `expect "Bend radius (model)"`
23. `expect "Heat (model)"`

- Expected: a control or text containing `Heat (model)`
- Saw: not found in the widget tree

![F-010](shots/38-run-card-checks-1366x600-1366x768-05-finding-10.png)

### F-011 S3 `Bend radius (model)` not on screen

Scenario `38-run-card-checks-1366x600` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cable-checks.novo`
2. `wait 20`
3. `resize 1366 600`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `key ctrl+k`
8. `wait 3`
9. `text wire runs`
10. `wait 4`
11. `key Enter`
12. `wait 40`
13. `click 1120 320`
14. `wait 60`
15. `shot card-top`
16. `click 1296 108`
17. `wait 40`
18. `shot front-view`
19. `scroll 1250 400 -800`
20. `wait 10`
21. `shot card-foot`
22. `expect "Bend radius (model)"`

- Expected: a control or text containing `Bend radius (model)`
- Saw: not found in the widget tree

![F-011](shots/38-run-card-checks-1366x600-1920x1080-04-finding-11.png)

### F-012 S3 `Heat (model)` not on screen

Scenario `38-run-card-checks-1366x600` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cable-checks.novo`
2. `wait 20`
3. `resize 1366 600`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `key ctrl+k`
8. `wait 3`
9. `text wire runs`
10. `wait 4`
11. `key Enter`
12. `wait 40`
13. `click 1120 320`
14. `wait 60`
15. `shot card-top`
16. `click 1296 108`
17. `wait 40`
18. `shot front-view`
19. `scroll 1250 400 -800`
20. `wait 10`
21. `shot card-foot`
22. `expect "Bend radius (model)"`
23. `expect "Heat (model)"`

- Expected: a control or text containing `Heat (model)`
- Saw: not found in the widget tree

![F-012](shots/38-run-card-checks-1366x600-1920x1080-05-finding-12.png)

### F-013 S4 6 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `400-3d-cooling-whatif` at 1920x1080. Kind: layout-maybe.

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
16. `shot heat-panel`
17. `click_text "Cooling what-if"`
18. `wait 20`
19. `expect "Cooling what-if"`
20. `expect "MODEL, NOT MEASURED"`
21. `expect "Hottest day outside"`
22. `expect "Duty"`
23. `shot conditions`
24. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Warning: Device off its rail's middle' over 'Add fan inside'; 'Warning: Device off its rail's middle' over 'Add fan inside'; 'Warning: Device off its rail's middle' over 'Add fan inside'; 'Warning: Device off its rail's middle' over 'Add fan inside'; 'Warning: Device off its rail's middle (a...' over 'Add opening'

![F-013](shots/400-3d-cooling-whatif-1920x1080-03-finding-13.png)

### F-014 S4 6 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `400-3d-cooling-whatif` at 1920x1080. Kind: layout-maybe.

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
16. `shot heat-panel`
17. `click_text "Cooling what-if"`
18. `wait 20`
19. `expect "Cooling what-if"`
20. `expect "MODEL, NOT MEASURED"`
21. `expect "Hottest day outside"`
22. `expect "Duty"`
23. `shot conditions`
24. `check_layout`
25. `click_text "Try the fixes"`
26. `wait_s 120`
27. `expect "Devices over limit"`
28. `expect "Tightest margin"`
29. `expect "Hottest air"`
30. `expect "Model estimate"`
31. `shot ranked-and-previewed`
32. `check_blank ranked-and-previewed`
33. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Warning: Device off its rail's middle' over 'Add fan inside'; 'Warning: Device off its rail's middle' over 'Add fan inside'; 'Warning: Device off its rail's middle' over 'Add fan inside'; 'Warning: Device off its rail's middle' over 'Add fan inside'; 'Warning: Device off its rail's middle (a...' over 'Add opening'

![F-014](shots/400-3d-cooling-whatif-1920x1080-06-finding-14.png)

### F-015 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `403-3d-cooling-whatif-layout-preview` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-whatif-layout.novo`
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
16. `click_text "Cooling what-if"`
17. `wait 20`
18. `click_text "Try the fixes"`
19. `wait_s 120`
20. `expect "Devices over limit"`
21. `expect "Model estimate"`
22. `shot ranked`
23. `scroll 250 420 -600`
24. `wait 10`
25. `shot ranked-scrolled`
26. `click_text "to cooler places"`
27. `wait 20`
28. `expect "Move: T1"`
29. `shot layout-move-previewed`
30. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Hide' over '4. Move 2 devices to cooler places'

![F-015](shots/403-3d-cooling-whatif-layout-preview-1366x768-04-finding-15.png)

### F-016 S4 6 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `405-3d-cooling-whatif-fan-note` at 1920x1080. Kind: layout-maybe.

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
16. `click_text "Cooling what-if"`
17. `wait 20`
18. `click_text "Try the fixes"`
19. `wait_s 120`
20. `expect "Devices over limit"`
21. `scroll 250 560 -150`
22. `wait 10`
23. `expect "under- or over-stated"`
24. `shot fan-note`
25. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Warning: Device off its rail's middle' over 'Add fan inside'; 'Warning: Device off its rail's middle' over 'Add fan inside'; 'Warning: Device off its rail's middle' over 'Add fan inside'; 'Warning: Device off its rail's middle' over 'Add fan inside'; 'Warning: Device off its rail's middle (a...' over 'Add opening'

![F-016](shots/405-3d-cooling-whatif-fan-note-1920x1080-02-finding-16.png)

### F-017 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `406-3d-cooling-whatif-layout-preview-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-whatif-layout.novo`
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
16. `click_text "Cooling what-if"`
17. `wait 20`
18. `click_text "Try the fixes"`
19. `wait_s 120`
20. `expect "Devices over limit"`
21. `expect "Model estimate"`
22. `shot ranked`
23. `scroll 250 750 -900`
24. `wait 10`
25. `shot ranked-scrolled`
26. `click_text "to cooler places"`
27. `wait 20`
28. `expect "Move: T1"`
29. `shot layout-move-previewed`
30. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Try again with these' over '2. Add: Vent in, vent out (no power)'

![F-017](shots/406-3d-cooling-whatif-layout-preview-1920-1920x1080-04-finding-17.png)

### F-018 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `407-3d-cooling-whatif-beside-stream` at 1920x1080. Kind: layout-maybe.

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
16. `click_text "Cooling what-if"`
17. `wait 20`
18. `click_text "Try the fixes"`
19. `wait_s 120`
20. `expect "Devices over limit"`
21. `scroll 250 560 -400`
22. `wait 10`
23. `expect "Beside the assumed fan stream"`
24. `shot beside-stream`
25. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Warning: Device off its rail's middle (a...' over 'Add opening'; 'Warning: Device off its rail's middle' over 'Add opening'; 'Warning: Device off its rail's middle (a...' over 'light powder coat'

![F-018](shots/407-3d-cooling-whatif-beside-stream-1920x1080-02-finding-18.png)

### F-019 S3 `Space above` not on screen

Scenario `41-3d-select-clearance` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click 23 722`
6. `wait 10`
7. `click_text Layers`
8. `wait 15`
9. `click_text "Dimensions in 3D"`
10. `wait 10`
11. `click_text Collapse`
12. `wait 10`
13. `click 1295 124`
14. `wait 40`
15. `click 550 393`
16. `wait 20`
17. `move 1000 600`
18. `wait 20`
19. `expect "Space above"`

- Expected: a control or text containing `Space above`
- Saw: not found in the widget tree

![F-019](shots/41-3d-select-clearance-1366x768-01-finding-19.png)

### F-020 S3 `Shield core added` not on screen

Scenario `420-emc-fixit-cable-card-preview-light` at 1366x768. Kind: expect.

Steps:

1. `key ctrl+k`
2. `wait 6`
3. `text preferences`
4. `wait 8`
5. `key Enter`
6. `wait 10`
7. `click_text Light`
8. `wait 10`
9. `key Escape`
10. `wait 20`
11. `key ctrl+k`
12. `wait 6`
13. `text open emc example`
14. `wait 8`
15. `key Enter`
16. `wait 30`
17. `key PageDown`
18. `wait 8`
19. `key PageDown`
20. `wait 12`
21. `key ctrl+k`
22. `wait 6`
23. `text emc net classes`
24. `wait 8`
25. `key Enter`
26. `wait 20`
27. `click 222 470`
28. `wait 12`
29. `expect "Cable =A1+CAB-W2"`
30. `scroll 1180 400 2000`
31. `wait 8`
32. `click_text "Preview: Use a shielded cable." #1`
33. `wait 10`
34. `expect "Preview on a copy of the project"`
35. `expect "Shield core added"`

- Expected: a control or text containing `Shield core added`
- Saw: not found in the widget tree

![F-020](shots/420-emc-fixit-cable-card-preview-light-1366x768-01-finding-20.png)

### F-021 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `420-emc-fixit-cable-card-preview-light` at 1366x768. Kind: layout-maybe.

Steps:

1. `key ctrl+k`
2. `wait 6`
3. `text preferences`
4. `wait 8`
5. `key Enter`
6. `wait 10`
7. `click_text Light`
8. `wait 10`
9. `key Escape`
10. `wait 20`
11. `key ctrl+k`
12. `wait 6`
13. `text open emc example`
14. `wait 8`
15. `key Enter`
16. `wait 30`
17. `key PageDown`
18. `wait 8`
19. `key PageDown`
20. `wait 12`
21. `key ctrl+k`
22. `wait 6`
23. `text emc net classes`
24. `wait 8`
25. `key Enter`
26. `wait 20`
27. `click 222 470`
28. `wait 12`
29. `expect "Cable =A1+CAB-W2"`
30. `scroll 1180 400 2000`
31. `wait 8`
32. `click_text "Preview: Use a shielded cable." #1`
33. `wait 10`
34. `expect "Preview on a copy of the project"`
35. `expect "Shield core added"`
36. `key Home`
37. `wait 12`
38. `shot 01-cable-preview-light`
39. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '3 Drive and signals' over 'Earth and bonding  (1)'; 'Switch page' over 'Earth and bonding  (1)'; 'Ctrl+K' over 'Earth and bonding  (1)'

![F-021](shots/420-emc-fixit-cable-card-preview-light-1366x768-03-finding-21.png)

### F-022 S3 `Shield core added` not on screen

Scenario `421-emc-fixit-cable-card-preview-light-1920` at 1920x1080. Kind: expect.

Steps:

1. `key ctrl+k`
2. `wait 6`
3. `text preferences`
4. `wait 8`
5. `key Enter`
6. `wait 10`
7. `click_text Light`
8. `wait 10`
9. `key Escape`
10. `wait 20`
11. `key ctrl+k`
12. `wait 6`
13. `text open emc example`
14. `wait 8`
15. `key Enter`
16. `wait 30`
17. `key PageDown`
18. `wait 8`
19. `key PageDown`
20. `wait 12`
21. `key ctrl+k`
22. `wait 6`
23. `text emc net classes`
24. `wait 8`
25. `key Enter`
26. `wait 20`
27. `click 609 500`
28. `wait 12`
29. `expect "Cable =A1+CAB-W2"`
30. `scroll 1180 400 2000`
31. `wait 8`
32. `click_text "Preview: Use a shielded cable." #1`
33. `wait 10`
34. `expect "Preview on a copy of the project"`
35. `expect "Shield core added"`

- Expected: a control or text containing `Shield core added`
- Saw: not found in the widget tree

![F-022](shots/421-emc-fixit-cable-card-preview-light-1920-1920x1080-01-finding-22.png)

### F-023 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `432-emc-fixit-route-another-duct-light` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet-two-ducts.novo`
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
19. `expect "Preview: Route the wire in another duct"`
20. `click_text "Preview: Route the wire in another duct" #1`
21. `wait 10`
22. `expect "Preview on a copy of the project"`
23. `expect "Clears EMC-01"`
24. `shot 01-preview`
25. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cabinet' over 'Close window'

![F-023](shots/432-emc-fixit-route-another-duct-light-1366x768-02-finding-23.png)

### F-024 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `432-emc-fixit-route-another-duct-light` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet-two-ducts.novo`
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
19. `expect "Preview: Route the wire in another duct"`
20. `click_text "Preview: Route the wire in another duct" #1`
21. `wait 10`
22. `expect "Preview on a copy of the project"`
23. `expect "Clears EMC-01"`
24. `shot 01-preview`
25. `check_layout`
26. `click_text "Apply (one undo step)" #1`
27. `wait 15`
28. `expect "Wire asked to stay out of the duct"`
29. `expect_not "Preview on a copy of the project"`
30. `shot 02-applied`
31. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cabinet' over 'Close window'

![F-024](shots/432-emc-fixit-route-another-duct-light-1366x768-04-finding-24.png)

### F-025 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `432-emc-fixit-route-another-duct-light` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet-two-ducts.novo`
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
19. `expect "Preview: Route the wire in another duct"`
20. `click_text "Preview: Route the wire in another duct" #1`
21. `wait 10`
22. `expect "Preview on a copy of the project"`
23. `expect "Clears EMC-01"`
24. `shot 01-preview`
25. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: ' New' over 'Run the EMC rules with the design checks'

![F-025](shots/432-emc-fixit-route-another-duct-light-1920x1080-02-finding-25.png)

### F-026 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `432-emc-fixit-route-another-duct-light` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet-two-ducts.novo`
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
19. `expect "Preview: Route the wire in another duct"`
20. `click_text "Preview: Route the wire in another duct" #1`
21. `wait 10`
22. `expect "Preview on a copy of the project"`
23. `expect "Clears EMC-01"`
24. `shot 01-preview`
25. `check_layout`
26. `click_text "Apply (one undo step)" #1`
27. `wait 15`
28. `expect "Wire asked to stay out of the duct"`
29. `expect_not "Preview on a copy of the project"`
30. `shot 02-applied`
31. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: ' New' over 'Run the EMC rules with the design checks'

![F-026](shots/432-emc-fixit-route-another-duct-light-1920x1080-04-finding-26.png)

### F-027 S3 `Space above` not on screen

Scenario `44-3d-edit-device` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click 1295 124`
6. `wait 40`
7. `click 550 393`
8. `wait 20`
9. `expect "Space above"`

- Expected: a control or text containing `Space above`
- Saw: not found in the widget tree

![F-027](shots/44-3d-edit-device-1366x768-01-finding-27.png)

### F-028 S3 step failed: click_text Rotate

Scenario `44-3d-edit-device` at 1366x768. Kind: step.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click 1295 124`
6. `wait 40`
7. `click 550 393`
8. `wait 20`
9. `expect "Space above"`
10. `shot selected`
11. `key Right`
12. `wait 10`
13. `key Right`
14. `wait 10`
15. `shot nudged`
16. `click_text Rotate`

- Expected: the step runs
- Saw: no enabled widget labelled `Rotate` (match 1)

![F-028](shots/44-3d-edit-device-1366x768-04-finding-28.png)

### F-029 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `44-cooling-selection-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-wire-heat.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click 24 427`
6. `wait 20`
7. `try click_text Cancel`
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
20. `shot natural`
21. `check_layout`
22. `click_text "40.0 °C"`
23. `key ctrl+a`
24. `text 35`
25. `key Enter`
26. `wait 20`
27. `shot proposal`
28. `check_blank proposal`
29. `move 1740 450`
30. `wait 5`
31. `scroll 1740 450 -150`
32. `wait 10`
33. `shot scrolled-to-caveat`
34. `expect "maker's selection tool decides"`
35. `click_text "Must stay closed (no fans)"`
36. `wait 10`
37. `shot closed`
38. `check_layout`
39. `click_text Cabinet #1`
40. `wait 30`
41. `key ctrl+k`
42. `wait 3`
43. `text Simulate heat of the cabinet`
44. `wait 4`
45. `key Enter`
46. `wait_s 150`
47. `click_text "Cooling selection"`
48. `wait 10`
49. `shot cabinet-panel`
50. `check_blank cabinet-panel`
51. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '✔ Heat done' over 'Notes on this run (4)'

![F-029](shots/44-cooling-selection-1920-1920x1080-08-finding-29.png)

### F-030 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `440-emc-fixit-before-after-3d` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet-bonding.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text emc check`
6. `wait 8`
7. `key Enter`
8. `wait 30`
9. `scroll 360 400 -300`
10. `wait 10`
11. `click_text "Preview: Scrape the mounting area bare" #1`
12. `wait 10`
13. `click_text "In 3D"`
14. `wait 40`
15. `expect "Previewing a fix"`
16. `expect "Showing the cabinet as it would be"`
17. `shot 01-after`
18. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Warning: Devices too close (and 1 more)' over '✔ Hot spots'

![F-030](shots/440-emc-fixit-before-after-3d-1366x768-02-finding-30.png)

### F-031 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `440-emc-fixit-before-after-3d` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet-bonding.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text emc check`
6. `wait 8`
7. `key Enter`
8. `wait 30`
9. `scroll 360 400 -300`
10. `wait 10`
11. `click_text "Preview: Scrape the mounting area bare" #1`
12. `wait 10`
13. `click_text "In 3D"`
14. `wait 40`
15. `expect "Previewing a fix"`
16. `expect "Showing the cabinet as it would be"`
17. `shot 01-after`
18. `check_layout`
19. `click_text Before #1`
20. `wait 20`
21. `expect "Showing the cabinet as it is"`
22. `shot 02-before`
23. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Warning: Devices too close (and 1 more)' over '✔ Bonding'

![F-031](shots/440-emc-fixit-before-after-3d-1366x768-04-finding-31.png)

### F-032 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `442-emc-fixit-before-after-light` at 1366x768. Kind: layout-maybe.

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
23. `click_text "In 3D"`
24. `wait 40`
25. `expect "Previewing a fix"`
26. `shot 01-after-light`
27. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Warning: Devices too close (and 1 more)' over '✔ Hot spots'

![F-032](shots/442-emc-fixit-before-after-light-1366x768-02-finding-32.png)

### F-033 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `442-emc-fixit-before-after-light` at 1366x768. Kind: layout-maybe.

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
23. `click_text "In 3D"`
24. `wait 40`
25. `expect "Previewing a fix"`
26. `shot 01-after-light`
27. `check_layout`
28. `click_text Before #1`
29. `wait 20`
30. `shot 02-before-light`
31. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Warning: Devices too close (and 1 more)' over '✔ Bonding'

![F-033](shots/442-emc-fixit-before-after-light-1366x768-04-finding-33.png)

### F-034 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `443-emc-fixit-before-after-shield-3d` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet-shields.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text emc check`
6. `wait 8`
7. `key Enter`
8. `wait 30`
9. `scroll 360 400 -450`
10. `wait 10`
11. `click_text "Preview: Shorten the pigtail" #1`
12. `wait 10`
13. `expect "Clears EMC-05"`
14. `click_text "In 3D"`
15. `wait 40`
16. `expect "Previewing a fix"`
17. `expect "Showing the cabinet as it would be"`
18. `shot 01-after`
19. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Warning: Devices too close (and 1 more)' over '✔ Shields'; 'Warning: Devices too close (and 1 more)' over '✔ Hot spots'

![F-034](shots/443-emc-fixit-before-after-shield-3d-1366x768-02-finding-34.png)

### F-035 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `443-emc-fixit-before-after-shield-3d` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet-shields.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text emc check`
6. `wait 8`
7. `key Enter`
8. `wait 30`
9. `scroll 360 400 -450`
10. `wait 10`
11. `click_text "Preview: Shorten the pigtail" #1`
12. `wait 10`
13. `expect "Clears EMC-05"`
14. `click_text "In 3D"`
15. `wait 40`
16. `expect "Previewing a fix"`
17. `expect "Showing the cabinet as it would be"`
18. `shot 01-after`
19. `check_layout`
20. `click_text Before #1`
21. `wait 20`
22. `expect "Showing the cabinet as it is"`
23. `shot 02-before`
24. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Warning: Devices too close (and 1 more)' over '✔ Shields'

![F-035](shots/443-emc-fixit-before-after-shield-3d-1366x768-04-finding-35.png)

### F-036 S3 `edge to edge` not on screen

Scenario `452-emc-fixit-keep-clear-light` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/emc-cabinet-keep-clear.novo`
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
19. `expect "Preview: Route the two wires in ducts at least"`
20. `click_text "Preview: Route the two wires in ducts at least" #1`
21. `wait 10`
22. `expect "Preview on a copy of the project"`
23. `expect "Clears EMC-01"`
24. `expect "edge to edge"`

- Expected: a control or text containing `edge to edge`
- Saw: not found in the widget tree

![F-036](shots/452-emc-fixit-keep-clear-light-1366x768-01-finding-36.png)

### F-037 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `452-emc-fixit-keep-clear-light` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet-keep-clear.novo`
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
19. `expect "Preview: Route the two wires in ducts at least"`
20. `click_text "Preview: Route the two wires in ducts at least" #1`
21. `wait 10`
22. `expect "Preview on a copy of the project"`
23. `expect "Clears EMC-01"`
24. `expect "edge to edge"`
25. `shot 01-preview`
26. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cabinet' over 'Close window'

![F-037](shots/452-emc-fixit-keep-clear-light-1366x768-03-finding-37.png)

### F-038 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `452-emc-fixit-keep-clear-light` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet-keep-clear.novo`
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
19. `expect "Preview: Route the two wires in ducts at least"`
20. `click_text "Preview: Route the two wires in ducts at least" #1`
21. `wait 10`
22. `expect "Preview on a copy of the project"`
23. `expect "Clears EMC-01"`
24. `expect "edge to edge"`
25. `shot 01-preview`
26. `check_layout`
27. `click_text "Apply (one undo step)" #1`
28. `wait 15`
29. `expect "cut length"`
30. `expect_not "Preview on a copy of the project"`
31. `shot 02-applied`
32. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cabinet' over 'Close window'

![F-038](shots/452-emc-fixit-keep-clear-light-1366x768-05-finding-38.png)

### F-039 S3 `edge to edge` not on screen

Scenario `452-emc-fixit-keep-clear-light` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/emc-cabinet-keep-clear.novo`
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
19. `expect "Preview: Route the two wires in ducts at least"`
20. `click_text "Preview: Route the two wires in ducts at least" #1`
21. `wait 10`
22. `expect "Preview on a copy of the project"`
23. `expect "Clears EMC-01"`
24. `expect "edge to edge"`

- Expected: a control or text containing `edge to edge`
- Saw: not found in the widget tree

![F-039](shots/452-emc-fixit-keep-clear-light-1920x1080-01-finding-39.png)

### F-040 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `452-emc-fixit-keep-clear-light` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet-keep-clear.novo`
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
19. `expect "Preview: Route the two wires in ducts at least"`
20. `click_text "Preview: Route the two wires in ducts at least" #1`
21. `wait 10`
22. `expect "Preview on a copy of the project"`
23. `expect "Clears EMC-01"`
24. `expect "edge to edge"`
25. `shot 01-preview`
26. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: ' New' over 'Run the EMC rules with the design checks'

![F-040](shots/452-emc-fixit-keep-clear-light-1920x1080-03-finding-40.png)

### F-041 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `452-emc-fixit-keep-clear-light` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet-keep-clear.novo`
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
19. `expect "Preview: Route the two wires in ducts at least"`
20. `click_text "Preview: Route the two wires in ducts at least" #1`
21. `wait 10`
22. `expect "Preview on a copy of the project"`
23. `expect "Clears EMC-01"`
24. `expect "edge to edge"`
25. `shot 01-preview`
26. `check_layout`
27. `click_text "Apply (one undo step)" #1`
28. `wait 15`
29. `expect "cut length"`
30. `expect_not "Preview on a copy of the project"`
31. `shot 02-applied`
32. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Edit' over 'Help'; ' New' over 'Run the EMC rules with the design checks'

![F-041](shots/452-emc-fixit-keep-clear-light-1920x1080-05-finding-41.png)

### F-042 S3 `not heat, airflow` not on screen

Scenario `461-emc-fixit-move-device-light` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/emc-cabinet.novo`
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
19. `expect "Preview: Move it to the nearest free spot"`
20. `scroll 360 400 -260`
21. `wait 6`
22. `click_text "Preview: Move it to the nearest free spot" #1`
23. `wait 10`
24. `expect "Preview on a copy of the project"`
25. `expect "Clears EMC-17"`
26. `expect "not heat, airflow"`

- Expected: a control or text containing `not heat, airflow`
- Saw: not found in the widget tree

![F-042](shots/461-emc-fixit-move-device-light-1366x768-01-finding-42.png)

### F-043 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `461-emc-fixit-move-device-light` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet.novo`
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
19. `expect "Preview: Move it to the nearest free spot"`
20. `scroll 360 400 -260`
21. `wait 6`
22. `click_text "Preview: Move it to the nearest free spot" #1`
23. `wait 10`
24. `expect "Preview on a copy of the project"`
25. `expect "Clears EMC-17"`
26. `expect "not heat, airflow"`
27. `shot 01-preview`
28. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cabinet' over 'Close window'

![F-043](shots/461-emc-fixit-move-device-light-1366x768-03-finding-43.png)

### F-044 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `461-emc-fixit-move-device-light` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet.novo`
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
19. `expect "Preview: Move it to the nearest free spot"`
20. `scroll 360 400 -260`
21. `wait 6`
22. `click_text "Preview: Move it to the nearest free spot" #1`
23. `wait 10`
24. `expect "Preview on a copy of the project"`
25. `expect "Clears EMC-17"`
26. `expect "not heat, airflow"`
27. `shot 01-preview`
28. `check_layout`
29. `click_text "Apply (one undo step)" #1`
30. `wait 15`
31. `expect "nearest free spot"`
32. `expect_not "Preview on a copy of the project"`
33. `shot 02-applied`
34. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cabinet' over 'Close window'

![F-044](shots/461-emc-fixit-move-device-light-1366x768-05-finding-44.png)

### F-045 S3 `not heat, airflow` not on screen

Scenario `461-emc-fixit-move-device-light` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/emc-cabinet.novo`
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
19. `expect "Preview: Move it to the nearest free spot"`
20. `scroll 360 400 -260`
21. `wait 6`
22. `click_text "Preview: Move it to the nearest free spot" #1`
23. `wait 10`
24. `expect "Preview on a copy of the project"`
25. `expect "Clears EMC-17"`
26. `expect "not heat, airflow"`

- Expected: a control or text containing `not heat, airflow`
- Saw: not found in the widget tree

![F-045](shots/461-emc-fixit-move-device-light-1920x1080-01-finding-45.png)

### F-046 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `461-emc-fixit-move-device-light` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet.novo`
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
19. `expect "Preview: Move it to the nearest free spot"`
20. `scroll 360 400 -260`
21. `wait 6`
22. `click_text "Preview: Move it to the nearest free spot" #1`
23. `wait 10`
24. `expect "Preview on a copy of the project"`
25. `expect "Clears EMC-17"`
26. `expect "not heat, airflow"`
27. `shot 01-preview`
28. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: ' New' over 'Run the EMC rules with the design checks'

![F-046](shots/461-emc-fixit-move-device-light-1920x1080-03-finding-46.png)

### F-047 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `461-emc-fixit-move-device-light` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet.novo`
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
19. `expect "Preview: Move it to the nearest free spot"`
20. `scroll 360 400 -260`
21. `wait 6`
22. `click_text "Preview: Move it to the nearest free spot" #1`
23. `wait 10`
24. `expect "Preview on a copy of the project"`
25. `expect "Clears EMC-17"`
26. `expect "not heat, airflow"`
27. `shot 01-preview`
28. `check_layout`
29. `click_text "Apply (one undo step)" #1`
30. `wait 15`
31. `expect "nearest free spot"`
32. `expect_not "Preview on a copy of the project"`
33. `shot 02-applied`
34. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: ' New' over 'Run the EMC rules with the design checks'; 'Cables (0)' over '-T1:U to -M1:U1: 80 of 100, high'

![F-047](shots/461-emc-fixit-move-device-light-1920x1080-05-finding-47.png)

### F-048 S3 `modelled field there` not on screen

Scenario `471-emc-fixit-move-out-of-field-light` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/emc-field.novo`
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
19. `scroll 360 400 -700`
20. `wait 6`
21. `shot 00-scrolled`
22. `expect "Preview: Move it to the nearest free spot where the modelled field"`
23. `click_text "Preview: Move it to the nearest free spot where the modelled field" #1`
24. `wait 10`
25. `expect "Preview on a copy of the project"`
26. `expect "modelled field there"`

- Expected: a control or text containing `modelled field there`
- Saw: not found in the widget tree

![F-048](shots/471-emc-fixit-move-out-of-field-light-1366x768-02-finding-48.png)

### F-049 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `471-emc-fixit-move-out-of-field-light` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-field.novo`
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
19. `scroll 360 400 -700`
20. `wait 6`
21. `shot 00-scrolled`
22. `expect "Preview: Move it to the nearest free spot where the modelled field"`
23. `click_text "Preview: Move it to the nearest free spot where the modelled field" #1`
24. `wait 10`
25. `expect "Preview on a copy of the project"`
26. `expect "modelled field there"`
27. `expect "Eases EMC-19"`
28. `expect "(one eased)"`
29. `shot 01-preview`
30. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cabinet' over 'Close window'

![F-049](shots/471-emc-fixit-move-out-of-field-light-1366x768-04-finding-49.png)

### F-050 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `471-emc-fixit-move-out-of-field-light` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-field.novo`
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
19. `scroll 360 400 -700`
20. `wait 6`
21. `shot 00-scrolled`
22. `expect "Preview: Move it to the nearest free spot where the modelled field"`
23. `click_text "Preview: Move it to the nearest free spot where the modelled field" #1`
24. `wait 10`
25. `expect "Preview on a copy of the project"`
26. `expect "modelled field there"`
27. `expect "Eases EMC-19"`
28. `expect "(one eased)"`
29. `shot 01-preview`
30. `check_layout`
31. `click_text "Apply (one undo step)" #1`
32. `wait 15`
33. `expect "New position"`
34. `expect_not "Preview on a copy of the project"`
35. `shot 02-applied`
36. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cabinet' over 'Close window'

![F-050](shots/471-emc-fixit-move-out-of-field-light-1366x768-06-finding-50.png)

### F-051 S3 `modelled field there` not on screen

Scenario `471-emc-fixit-move-out-of-field-light` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/emc-field.novo`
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
19. `scroll 360 400 -700`
20. `wait 6`
21. `shot 00-scrolled`
22. `expect "Preview: Move it to the nearest free spot where the modelled field"`
23. `click_text "Preview: Move it to the nearest free spot where the modelled field" #1`
24. `wait 10`
25. `expect "Preview on a copy of the project"`
26. `expect "modelled field there"`

- Expected: a control or text containing `modelled field there`
- Saw: not found in the widget tree

![F-051](shots/471-emc-fixit-move-out-of-field-light-1920x1080-02-finding-51.png)

### F-052 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `471-emc-fixit-move-out-of-field-light` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-field.novo`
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
19. `scroll 360 400 -700`
20. `wait 6`
21. `shot 00-scrolled`
22. `expect "Preview: Move it to the nearest free spot where the modelled field"`
23. `click_text "Preview: Move it to the nearest free spot where the modelled field" #1`
24. `wait 10`
25. `expect "Preview on a copy of the project"`
26. `expect "modelled field there"`
27. `expect "Eases EMC-19"`
28. `expect "(one eased)"`
29. `shot 01-preview`
30. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: ' New' over 'Run the EMC rules with the design checks'

![F-052](shots/471-emc-fixit-move-out-of-field-light-1920x1080-04-finding-52.png)

### F-053 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `471-emc-fixit-move-out-of-field-light` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-field.novo`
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
19. `scroll 360 400 -700`
20. `wait 6`
21. `shot 00-scrolled`
22. `expect "Preview: Move it to the nearest free spot where the modelled field"`
23. `click_text "Preview: Move it to the nearest free spot where the modelled field" #1`
24. `wait 10`
25. `expect "Preview on a copy of the project"`
26. `expect "modelled field there"`
27. `expect "Eases EMC-19"`
28. `expect "(one eased)"`
29. `shot 01-preview`
30. `check_layout`
31. `click_text "Apply (one undo step)" #1`
32. `wait 15`
33. `expect "New position"`
34. `expect_not "Preview on a copy of the project"`
35. `shot 02-applied`
36. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: ' New' over 'Run the EMC rules with the design checks'

![F-053](shots/471-emc-fixit-move-out-of-field-light-1920x1080-06-finding-53.png)

### F-054 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `481-emc-door-hinge-light` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet-door.novo`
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
19. `scroll 360 400 -250`
20. `wait 6`
21. `shot 00-scrolled`
22. `expect "EMC-12"`
23. `expect "hinge"`
24. `shot 01-findings`
25. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cabinet' over 'Close window'

![F-054](shots/481-emc-door-hinge-light-1366x768-03-finding-54.png)

### F-055 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `481-emc-door-hinge-light` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet-door.novo`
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
19. `scroll 360 400 -250`
20. `wait 6`
21. `shot 00-scrolled`
22. `expect "EMC-12"`
23. `expect "hinge"`
24. `shot 01-findings`
25. `check_layout`
26. `expect "Preview: Bond the door to the frame with a short strap"`
27. `click_text "Preview: Bond the door to the frame with a short strap" #1`
28. `wait 10`
29. `expect "Preview on a copy of the project"`
30. `expect "Clears EMC-12"`
31. `shot 02-preview`
32. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cabinet' over 'Close window'

![F-055](shots/481-emc-door-hinge-light-1366x768-05-finding-55.png)

### F-056 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `481-emc-door-hinge-light` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet-door.novo`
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
19. `scroll 360 400 -250`
20. `wait 6`
21. `shot 00-scrolled`
22. `expect "EMC-12"`
23. `expect "hinge"`
24. `shot 01-findings`
25. `check_layout`
26. `expect "Preview: Bond the door to the frame with a short strap"`
27. `click_text "Preview: Bond the door to the frame with a short strap" #1`
28. `wait 10`
29. `expect "Preview on a copy of the project"`
30. `expect "Clears EMC-12"`
31. `shot 02-preview`
32. `check_layout`
33. `click_text "Apply (one undo step)" #1`
34. `wait 15`
35. `expect "Door stated as bonded"`
36. `expect_not "Preview on a copy of the project"`
37. `shot 03-applied`
38. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cabinet' over 'Close window'

![F-056](shots/481-emc-door-hinge-light-1366x768-07-finding-56.png)

### F-057 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `481-emc-door-hinge-light` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet-door.novo`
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
19. `scroll 360 400 -250`
20. `wait 6`
21. `shot 00-scrolled`
22. `expect "EMC-12"`
23. `expect "hinge"`
24. `shot 01-findings`
25. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: ' New' over 'Run the EMC rules with the design checks'

![F-057](shots/481-emc-door-hinge-light-1920x1080-03-finding-57.png)

### F-058 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `481-emc-door-hinge-light` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet-door.novo`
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
19. `scroll 360 400 -250`
20. `wait 6`
21. `shot 00-scrolled`
22. `expect "EMC-12"`
23. `expect "hinge"`
24. `shot 01-findings`
25. `check_layout`
26. `expect "Preview: Bond the door to the frame with a short strap"`
27. `click_text "Preview: Bond the door to the frame with a short strap" #1`
28. `wait 10`
29. `expect "Preview on a copy of the project"`
30. `expect "Clears EMC-12"`
31. `shot 02-preview`
32. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: ' New' over 'Run the EMC rules with the design checks'

![F-058](shots/481-emc-door-hinge-light-1920x1080-05-finding-58.png)

### F-059 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `481-emc-door-hinge-light` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet-door.novo`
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
19. `scroll 360 400 -250`
20. `wait 6`
21. `shot 00-scrolled`
22. `expect "EMC-12"`
23. `expect "hinge"`
24. `shot 01-findings`
25. `check_layout`
26. `expect "Preview: Bond the door to the frame with a short strap"`
27. `click_text "Preview: Bond the door to the frame with a short strap" #1`
28. `wait 10`
29. `expect "Preview on a copy of the project"`
30. `expect "Clears EMC-12"`
31. `shot 02-preview`
32. `check_layout`
33. `click_text "Apply (one undo step)" #1`
34. `wait 15`
35. `expect "Door stated as bonded"`
36. `expect_not "Preview on a copy of the project"`
37. `shot 03-applied`
38. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: ' New' over 'Run the EMC rules with the design checks'; 'Cables (0)' over '-T1:U to -M1:U1: 50 of 100, medium'

![F-059](shots/481-emc-door-hinge-light-1920x1080-07-finding-59.png)

### F-060 S3 `Top left from the plate` not on screen

Scenario `49-3d-position-drag` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click 1295 124`
6. `wait 40`
7. `click 550 393`
8. `wait 20`
9. `expect "Top left from the plate"`

- Expected: a control or text containing `Top left from the plate`
- Saw: not found in the widget tree

![F-060](shots/49-3d-position-drag-1366x768-01-finding-60.png)

### F-061 S3 `150, 210 mm` not on screen

Scenario `49-3d-position-drag` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click 1295 124`
6. `wait 40`
7. `click 550 393`
8. `wait 20`
9. `expect "Top left from the plate"`
10. `click 1081 647`
11. `key ctrl+a`
12. `text 150`
13. `key Enter`
14. `wait 30`
15. `expect "150, 210 mm"`

- Expected: a control or text containing `150, 210 mm`
- Saw: not found in the widget tree

![F-061](shots/49-3d-position-drag-1366x768-02-finding-61.png)

### F-062 S3 `55, 210 mm` not on screen

Scenario `49-3d-position-drag` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click 1295 124`
6. `wait 40`
7. `click 550 393`
8. `wait 20`
9. `expect "Top left from the plate"`
10. `click 1081 647`
11. `key ctrl+a`
12. `text 150`
13. `key Enter`
14. `wait 30`
15. `expect "150, 210 mm"`
16. `shot typed-position`
17. `click 24 118`
18. `wait 10`
19. `drag 640 410 740 410`
20. `wait 30`
21. `expect_not "150, 210 mm"`
22. `shot dragged`
23. `key ctrl+z`
24. `wait 20`
25. `key ctrl+z`
26. `wait 30`
27. `expect "55, 210 mm"`

- Expected: a control or text containing `55, 210 mm`
- Saw: not found in the widget tree

![F-062](shots/49-3d-position-drag-1366x768-05-finding-62.png)

### F-063 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `491-emc-record-buttons-light` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet-door.novo`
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
19. `expect "Save EMC record (PDF)"`
20. `expect "Save EMC record (Excel)"`
21. `shot 00-buttons`
22. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cabinet' over 'Close window'

![F-063](shots/491-emc-record-buttons-light-1366x768-02-finding-63.png)

### F-064 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `491-emc-record-buttons-light` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet-door.novo`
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
19. `expect "Save EMC record (PDF)"`
20. `expect "Save EMC record (Excel)"`
21. `shot 00-buttons`
22. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: ' New' over 'Run the EMC rules with the design checks'

![F-064](shots/491-emc-record-buttons-light-1920x1080-02-finding-64.png)

### F-065 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `55-cable-cross-cabinet` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cable-cross.novo`
2. `wait 20`
3. `resize 1366 768`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `key ctrl+k`
8. `wait 3`
9. `text wire runs`
10. `wait 4`
11. `key Enter`
12. `wait 40`
13. `shot list`
14. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '8   886 mm' over 'Not drawn (12)'

![F-065](shots/55-cable-cross-cabinet-1366x768-02-finding-65.png)

### F-066 S3 `other end is in` not on screen

Scenario `55-cable-cross-cabinet` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cable-cross.novo`
2. `wait 20`
3. `resize 1366 768`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `key ctrl+k`
8. `wait 3`
9. `text wire runs`
10. `wait 4`
11. `key Enter`
12. `wait 40`
13. `shot list`
14. `check_layout`
15. `scroll 1200 400 -300`
16. `scroll 1200 400 -300`
17. `wait 5`
18. `click_text "12   358 mm"`
19. `wait 60`
20. `shot card-top`
21. `expect "other end is in"`

- Expected: a control or text containing `other end is in`
- Saw: not found in the widget tree

![F-066](shots/55-cable-cross-cabinet-1366x768-04-finding-66.png)

### F-067 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `56-cable-cross-cabinet-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cable-cross.novo`
2. `wait 20`
3. `resize 1920 1080`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `key ctrl+k`
8. `wait 3`
9. `text wire runs`
10. `wait 4`
11. `key Enter`
12. `wait 40`
13. `shot list`
14. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '11   610 mm' over 'Not drawn (12)'

![F-067](shots/56-cable-cross-cabinet-1920-1920x1080-02-finding-67.png)

### F-068 S3 `other end is in` not on screen

Scenario `56-cable-cross-cabinet-1920` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cable-cross.novo`
2. `wait 20`
3. `resize 1920 1080`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `key ctrl+k`
8. `wait 3`
9. `text wire runs`
10. `wait 4`
11. `key Enter`
12. `wait 40`
13. `shot list`
14. `check_layout`
15. `scroll 1760 400 -300`
16. `scroll 1760 400 -300`
17. `wait 5`
18. `click_text "12   358 mm"`
19. `wait 60`
20. `shot card-top`
21. `expect "other end is in"`

- Expected: a control or text containing `other end is in`
- Saw: not found in the widget tree

![F-068](shots/56-cable-cross-cabinet-1920-1920x1080-04-finding-68.png)

### F-069 S3 `Set a mounting plate in the Cabinet` is on screen

Scenario `630-ctrl-n-from-3d-shows-schematic` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 40`
5. `expect "Open door"`
6. `key ctrl+n`
7. `wait 25`
8. `shot after-ctrl-n`
9. `expect_not "Set a mounting plate in the Cabinet"`

- Expected: nothing containing `Set a mounting plate in the Cabinet`
- Saw: found in the widget tree

![F-069](shots/630-ctrl-n-from-3d-shows-schematic-1366x768-02-finding-69.png)

### F-070 S3 `Press Q to place a symbol` not on screen

Scenario `630-ctrl-n-from-3d-shows-schematic` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 40`
5. `expect "Open door"`
6. `key ctrl+n`
7. `wait 25`
8. `shot after-ctrl-n`
9. `expect_not "Set a mounting plate in the Cabinet"`
10. `expect "Press Q to place a symbol"`

- Expected: a control or text containing `Press Q to place a symbol`
- Saw: not found in the widget tree

![F-070](shots/630-ctrl-n-from-3d-shows-schematic-1366x768-03-finding-70.png)

### F-071 S3 `Set a mounting plate in the Cabinet` is on screen

Scenario `630-ctrl-n-from-3d-shows-schematic` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 40`
5. `expect "Open door"`
6. `key ctrl+n`
7. `wait 25`
8. `shot after-ctrl-n`
9. `expect_not "Set a mounting plate in the Cabinet"`

- Expected: nothing containing `Set a mounting plate in the Cabinet`
- Saw: found in the widget tree

![F-071](shots/630-ctrl-n-from-3d-shows-schematic-1920x1080-02-finding-71.png)

### F-072 S3 `Press Q to place a symbol` not on screen

Scenario `630-ctrl-n-from-3d-shows-schematic` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 40`
5. `expect "Open door"`
6. `key ctrl+n`
7. `wait 25`
8. `shot after-ctrl-n`
9. `expect_not "Set a mounting plate in the Cabinet"`
10. `expect "Press Q to place a symbol"`

- Expected: a control or text containing `Press Q to place a symbol`
- Saw: not found in the widget tree

![F-072](shots/630-ctrl-n-from-3d-shows-schematic-1920x1080-03-finding-72.png)

### F-073 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `721-app-menu` at 1366x768. Kind: layout-maybe.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Hidden`
10. `wait 6`
11. `key Escape`
12. `wait 8`
13. `shot bar-without-menu-names`
14. `key F10`
15. `wait 10`
16. `expect "About"`
17. `expect "Preferences"`
18. `shot file-dark`
19. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Simulate'; 'New project' over 'Help'; 'Open example' over 'Import'

![F-073](shots/721-app-menu-1366x768-03-finding-73.png)

### F-074 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `721-app-menu` at 1366x768. Kind: layout-maybe.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Hidden`
10. `wait 6`
11. `key Escape`
12. `wait 8`
13. `shot bar-without-menu-names`
14. `key F10`
15. `wait 10`
16. `expect "About"`
17. `expect "Preferences"`
18. `shot file-dark`
19. `check_layout`
20. `key alt+v`
21. `wait 6`
22. `expect "Reset panel layout"`
23. `shot view-dark`
24. `key alt+h`
25. `wait 6`
26. `shot help-dark`
27. `text pdf`
28. `wait 8`
29. `shot search-dark`
30. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Simulate'; 'New project' over 'Help'

![F-074](shots/721-app-menu-1366x768-07-finding-74.png)

### F-075 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `721-app-menu` at 1366x768. Kind: layout-maybe.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Hidden`
10. `wait 6`
11. `key Escape`
12. `wait 8`
13. `shot bar-without-menu-names`
14. `key F10`
15. `wait 10`
16. `expect "About"`
17. `expect "Preferences"`
18. `shot file-dark`
19. `check_layout`
20. `key alt+v`
21. `wait 6`
22. `expect "Reset panel layout"`
23. `shot view-dark`
24. `key alt+h`
25. `wait 6`
26. `shot help-dark`
27. `text pdf`
28. `wait 8`
29. `shot search-dark`
30. `check_layout`
31. `key Escape`
32. `wait 6`
33. `key ctrl+k`
34. `wait 6`
35. `text preferences`
36. `wait 8`
37. `key Enter`
38. `wait 10`
39. `click_text Light`
40. `wait 10`
41. `key Escape`
42. `wait 6`
43. `key F10`
44. `wait 10`
45. `shot file-light`
46. `key alt+v`
47. `wait 6`
48. `shot view-light`
49. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Simulate'; 'New project' over 'Help'

![F-075](shots/721-app-menu-1366x768-10-finding-75.png)

### F-076 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `721-app-menu` at 1920x1080. Kind: layout-maybe.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Hidden`
10. `wait 6`
11. `key Escape`
12. `wait 8`
13. `shot bar-without-menu-names`
14. `key F10`
15. `wait 10`
16. `expect "About"`
17. `expect "Preferences"`
18. `shot file-dark`
19. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Simulate'; 'New project' over 'Help'; 'Open example' over 'Import'

![F-076](shots/721-app-menu-1920x1080-03-finding-76.png)

### F-077 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `721-app-menu` at 1920x1080. Kind: layout-maybe.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Hidden`
10. `wait 6`
11. `key Escape`
12. `wait 8`
13. `shot bar-without-menu-names`
14. `key F10`
15. `wait 10`
16. `expect "About"`
17. `expect "Preferences"`
18. `shot file-dark`
19. `check_layout`
20. `key alt+v`
21. `wait 6`
22. `expect "Reset panel layout"`
23. `shot view-dark`
24. `key alt+h`
25. `wait 6`
26. `shot help-dark`
27. `text pdf`
28. `wait 8`
29. `shot search-dark`
30. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Simulate'; 'New project' over 'Help'

![F-077](shots/721-app-menu-1920x1080-07-finding-77.png)

### F-078 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `721-app-menu` at 1920x1080. Kind: layout-maybe.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Hidden`
10. `wait 6`
11. `key Escape`
12. `wait 8`
13. `shot bar-without-menu-names`
14. `key F10`
15. `wait 10`
16. `expect "About"`
17. `expect "Preferences"`
18. `shot file-dark`
19. `check_layout`
20. `key alt+v`
21. `wait 6`
22. `expect "Reset panel layout"`
23. `shot view-dark`
24. `key alt+h`
25. `wait 6`
26. `shot help-dark`
27. `text pdf`
28. `wait 8`
29. `shot search-dark`
30. `check_layout`
31. `key Escape`
32. `wait 6`
33. `key ctrl+k`
34. `wait 6`
35. `text preferences`
36. `wait 8`
37. `key Enter`
38. `wait 10`
39. `click_text Light`
40. `wait 10`
41. `key Escape`
42. `wait 6`
43. `key F10`
44. `wait 10`
45. `shot file-light`
46. `key alt+v`
47. `wait 6`
48. `shot view-light`
49. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Simulate'; 'New project' over 'Help'

![F-078](shots/721-app-menu-1920x1080-10-finding-78.png)

### F-079 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `723-app-menu-reasons` at 1366x768. Kind: layout-maybe.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Hidden`
10. `wait 6`
11. `key Escape`
12. `wait 8`
13. `key F10`
14. `wait 10`
15. `expect "About"`
16. `click_text "Revisions, "`
17. `wait 8`
18. `shot file-no-project`
19. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Simulate'; 'New project' over 'Help'; 'Learn…' over 'Import'

![F-079](shots/723-app-menu-reasons-1366x768-02-finding-79.png)

### F-080 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `723-app-menu-reasons` at 1366x768. Kind: layout-maybe.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Hidden`
10. `wait 6`
11. `key Escape`
12. `wait 8`
13. `key F10`
14. `wait 10`
15. `expect "About"`
16. `click_text "Revisions, "`
17. `wait 8`
18. `shot file-no-project`
19. `check_layout`
20. `key Escape`
21. `wait 6`
22. `key F10`
23. `wait 10`
24. `text pdf`
25. `wait 8`
26. `shot search-pdf`
27. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Simulate'; 'New project' over 'Help'

![F-080](shots/723-app-menu-reasons-1366x768-04-finding-80.png)

### F-081 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `723-app-menu-reasons` at 1920x1080. Kind: layout-maybe.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Hidden`
10. `wait 6`
11. `key Escape`
12. `wait 8`
13. `key F10`
14. `wait 10`
15. `expect "About"`
16. `click_text "Revisions, "`
17. `wait 8`
18. `shot file-no-project`
19. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Simulate'; 'New project' over 'Help'; 'Learn…' over 'Import'

![F-081](shots/723-app-menu-reasons-1920x1080-02-finding-81.png)

### F-082 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `723-app-menu-reasons` at 1920x1080. Kind: layout-maybe.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Hidden`
10. `wait 6`
11. `key Escape`
12. `wait 8`
13. `key F10`
14. `wait 10`
15. `expect "About"`
16. `click_text "Revisions, "`
17. `wait 8`
18. `shot file-no-project`
19. `check_layout`
20. `key Escape`
21. `wait 6`
22. `key F10`
23. `wait 10`
24. `text pdf`
25. `wait 8`
26. `shot search-pdf`
27. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Simulate'; 'New project' over 'Help'

![F-082](shots/723-app-menu-reasons-1920x1080-04-finding-82.png)

### F-083 S4 6 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7420-app-menu-file-pane` at 1366x768. Kind: layout-maybe.

Steps:

1. `open crates/novo-tests/tests/golden/v0.1-motor-starter.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Hidden`
10. `wait 6`
11. `key Escape`
12. `wait 8`
13. `key F10`
14. `wait 10`
15. `shot file-pane`
16. `expect "Recent"`
17. `expect "Move data in and out"`
18. `expect "Open v0.1-motor-starter"`
19. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Select' over 'File'; 'Place symbol' over 'Edit'; 'Connect' over 'Draw'; 'Cable' over 'View'; 'Add text' over 'Reports'

![F-083](shots/7420-app-menu-file-pane-1366x768-02-finding-83.png)

### F-084 S4 14 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7420-app-menu-file-pane` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open crates/novo-tests/tests/golden/v0.1-motor-starter.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `click_text Hidden`
10. `wait 6`
11. `key Escape`
12. `wait 8`
13. `key F10`
14. `wait 10`
15. `shot file-pane`
16. `expect "Recent"`
17. `expect "Move data in and out"`
18. `expect "Open v0.1-motor-starter"`
19. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Select' over 'File'; 'Place symbol' over 'Edit'; 'Connect' over 'Draw'; 'Cable' over 'View'; 'Add text' over 'Reports'

![F-084](shots/7420-app-menu-file-pane-1920x1080-02-finding-84.png)

### F-085 S3 `Simulate solves the air flow` not on screen

Scenario `7433-help-popup-scroll-1366x768` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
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
18. `try click_text Quick`
19. `wait 10`
20. `click_text Simulate #2`
21. `wait_s 200`
22. `click 1294 311`
23. `wait 10`
24. `expect "Simulate solves the air flow"`

- Expected: a control or text containing `Simulate solves the air flow`
- Saw: not found in the widget tree

![F-085](shots/7433-help-popup-scroll-1366x768-1366x768-01-finding-85.png)

### F-086 S3 `Enclosure temperatures are not yet validated` not on screen

Scenario `7433-help-popup-scroll-1366x768` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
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
18. `try click_text Quick`
19. `wait 10`
20. `click_text Simulate #2`
21. `wait_s 200`
22. `click 1294 311`
23. `wait 10`
24. `expect "Simulate solves the air flow"`
25. `shot popup-top`
26. `scroll 1190 520 -300`
27. `wait 6`
28. `expect "Enclosure temperatures are not yet validated"`

- Expected: a control or text containing `Enclosure temperatures are not yet validated`
- Saw: not found in the widget tree

![F-086](shots/7433-help-popup-scroll-1366x768-1366x768-03-finding-86.png)

### F-087 S3 `Started from the 2D estimate` not on screen

Scenario `7433-help-popup-scroll-1366x768` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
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
18. `try click_text Quick`
19. `wait 10`
20. `click_text Simulate #2`
21. `wait_s 200`
22. `click 1294 311`
23. `wait 10`
24. `expect "Simulate solves the air flow"`
25. `shot popup-top`
26. `scroll 1190 520 -300`
27. `wait 6`
28. `expect "Enclosure temperatures are not yet validated"`
29. `shot popup-scrolled`
30. `scroll 1190 520 -3000`
31. `wait 6`
32. `expect "Started from the 2D estimate"`

- Expected: a control or text containing `Started from the 2D estimate`
- Saw: not found in the widget tree

![F-087](shots/7433-help-popup-scroll-1366x768-1366x768-05-finding-87.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
