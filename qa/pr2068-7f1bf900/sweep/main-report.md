# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 211 run(s): 197 passed, 14 failed; 87 finding(s) (22 blocking, S1 to S3).

Program: `/home/user/ctb/debug/kopercad`, built 1796106810 (unix time), source at git 1ad7a6cf8a.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Tool dock: drag it by its background, it stays put; View > Reset panel layout brings it home (1102-tool-dock-drag) | Windows | 1366x768 | pass | - | 3 |
| Tool dock at 1920x1080: drag it by its background, it stays; View > Reset panel layout brings it home (1102b-tool-dock-drag-1920) | Windows | 1920x1080 | pass | - | 3 |
| 3D Heat vents (1920): the row under the pointer marks its opening (111-3d-heat-vents-hover-1920) | 3D | 1920x1080 | fail | F-001 | 1 |
| Dock the Inspector with its title-bar buttons, move it between edges and float it again (1366x768) (1120-dock-inspector) | Windows | 1366x768 | pass | - | 5 |
| Drag the Inspector's title bar to the left edge to dock it, drag the slot wider and double click its edge to reset (1366x768) (1121-dock-by-dragging) | Windows | 1366x768 | pass | - | 3 |
| Drag the Inspector's title bar to the left edge of the canvas to dock it next to the pinned Pages column, drag the slot wider and double click its edge to reset (1920x1080) (1122-dock-by-dragging-1920) | Windows | 1920x1080 | pass | - | 3 |
| Dock the Inspector with its title-bar buttons, move it between edges and float it again (1920x1080) (1123-dock-inspector-1920) | Windows | 1920x1080 | pass | - | 5 |
| Two docked panels share an edge: drag the divider between them, double click it to make them equal (1366x768) (1132-docked-panels-share-an-edge) | Windows | 1366x768 | pass | - | 3 |
| Two docked panels share an edge: drag the divider between them, double click it to make them equal (1920x1080) (1133-docked-panels-share-an-edge-1920) | Windows | 1920x1080 | pass | F-002, F-003, F-004 | 6 |
| Pages docks as a pane of the left strip with the button in its header, moves to the right strip and floats back to the column (1366x768) (1135-pages-docks-as-a-pane-1366) | Windows | 1366x768 | pass | - | 3 |
| Pages docks as a pane of the left strip with the button in its header, moves to the right strip and floats back to the column (1920x1080) (1135-pages-docks-as-a-pane-1920) | Windows | 1920x1080 | pass | - | 3 |
| The Reports list docks as a pane of the left strip with the button in its header and floats back to its column (1366x768) (1136-reports-list-docks-as-a-pane-1366) | Windows | 1366x768 | pass | - | 3 |
| The Reports list docks as a pane of the left strip with the button in its header and floats back to its column (1920x1080) (1136-reports-list-docks-as-a-pane-1920) | Windows | 1920x1080 | pass | - | 3 |
| A command window opens docked in the right strip, folds up to its title, unfolds, and Escape closes it (1366x768) (1140-command-window-docks-right-and-folds) | Windows | 1366x768 | pass | - | 4 |
| A command window opens docked in the right strip, folds up to its title, unfolds, and Escape closes it (1920x1080) (1141-command-window-docks-right-and-folds-1920) | Windows | 1920x1080 | fail | F-005 | 5 |
| A settings form (Preferences) opens docked in the right strip, folds, and its close button cancels (1366x768) (1142-form-docks-right-and-cancels) | Windows | 1366x768 | pass | - | 3 |
| A settings form (Preferences) opens docked in the right strip, folds, and its close button cancels (1920x1080) (1143-form-docks-right-and-cancels-1920) | Windows | 1920x1080 | pass | - | 3 |
| A card (Inspector) docked right folds up to its title and unfolds (1366x768) (1144-card-docks-right-and-folds) | Windows | 1366x768 | pass | - | 3 |
| Properties of the selection opens docked right, folds and unfolds (1366x768) (1145-selection-sheet-docks-and-folds) | Windows | 1366x768 | pass | - | 3 |
| Rename terminals opens docked right, folds, and its close button with text typed cancels (1366x768) (1146-terminal-edit-docks-folds-and-cancels) | Windows | 1366x768 | pass | - | 5 |
| The Defects and walk-throughs card docks at the right edge, folds and unfolds (1366x768) (1147-defects-card-docks-and-folds) | Windows | 1366x768 | pass | - | 4 |
| Ask Claude opens docked in the right strip (1366x768) (1150-ask-claude-docks) | Windows | 1366x768 | pass | - | 3 |
| Four command windows open at once stack in the right strip and each pane keeps a usable height (1366x768) (1151-four-windows-docked-at-once) | Windows | 1366x768 | pass | F-006 | 2 |
| Ask Claude opens docked in the right strip (1920x1080) (1153-ask-claude-docks-1920) | Windows | 1920x1080 | pass | - | 3 |
| 3D view: EMC view with the magnetic field estimate on the plate (151-emc-field-3d) | 3D | 1366x768 | fail | F-007 | 3 |
| 3D view: EMC view with the magnetic field estimate on the plate (151-emc-field-3d) | 3D | 1920x1080 | fail | F-008 | 3 |
| Several pages in the navigator on a small window: Ctrl and Shift click, drag as a block (Pages flyout) (1603-outline-multi-select-flyout) | Schematic | 1366x768 | pass | - | 7 |
| 3D view: EMC Bonding layer on a painted plate, close-up of the drive at 1366x768 (weak bond outline, drive height) (161-emc-bonding-3d-1366) | 3D | 1366x768 | pass | - | 3 |
| Cabinet: Rails and ducts refuses a duct turn that would lie over another duct (1612-rails-list-refuses-duct-overlap-1920) | Cabinet | 1920x1080 | pass | F-009 | 3 |
| Cabinet: Rails and ducts refuses a duct turn that would lie over another duct (1612-rails-list-refuses-duct-overlap) | Cabinet | 1366x768 | pass | F-010 | 3 |
| The Terminals drawer can be dragged taller (16170-terminals-drawer-resize) | Terminals | 1366x768 | pass | - | 2 |
| The Terminals drawer can be dragged taller (16171-terminals-drawer-resize-1920) | Terminals | 1920x1080 | pass | - | 2 |
| 3D view: EMC Bonding layer on a painted plate, close-up of the drive at 1920x1080 (weak bond outline, drive height) (162-emc-bonding-3d-1920) | 3D | 1920x1080 | pass | - | 3 |
| Route all: slotted ducts, wires round devices, wires along DIN rails (1652-route-all-slots-bodies-rails) | Cabinet | 1366x768 | pass | - | 3 |
| Route all: slotted ducts, wires round devices, wires along DIN rails (1652-route-all-slots-bodies-rails) | Cabinet | 1920x1080 | pass | - | 3 |
| Cabinet: the Arrange card, previews with their notes, Cancel stores nothing, Accept is one undo step (1366x768) (1720-cabinet-arrange-tools-1366) | Cabinet | 1366x768 | pass | - | 15 |
| Cabinet: the Arrange card, previews with their notes, Cancel stores nothing, Accept is one undo step (1920x1080) (1720-cabinet-arrange-tools-1920) | Cabinet | 1920x1080 | pass | - | 15 |
| Hoist in 3D: the crane picture opens from Ctrl+K and shows the hook of the hoist at rest (1730-hoist-3d) | Simulate | 1366x768 | pass | - | 1 |
| Hoist in 3D: the crane picture opens from Ctrl+K and shows the hook of the hoist at rest (1730-hoist-3d) | Simulate | 1920x1080 | pass | - | 1 |
| Hoist in 3D follows a run at 1366: the hook rises while the up button is held (1730b-hoist-3d-lifting) | Simulate | 1366x768 | pass | - | 3 |
| Hoist in 3D follows a run at 1920: the hook rises while the up button is held (1730c-hoist-3d-lifting-1920) | Simulate | 1920x1080 | pass | - | 3 |
| Hoist in 3D follows a travel drive: the bridge is driven by the axis of Drive run and the hook swings (1740-hoist-3d-travel) | Simulate | 1366x768 | pass | - | 5 |
| Hoist in 3D at 1920 follows a travel drive: the bridge is driven by the axis of Drive run and the hook swings (1740b-hoist-3d-travel-1920) | Simulate | 1920x1080 | pass | - | 5 |
| Hoist in 3D keeps its axis picks in the project: picking an axis is one undo step and undo puts it back (1750-hoist-3d-saved) | Simulate | 1366x768 | pass | - | 3 |
| Hoist in 3D draws the end limits of a picked travel axis as upright flags on the runway (1760-hoist-3d-travel-limits) | Simulate | 1366x768 | pass | - | 2 |
| Hoist in 3D at 1920x1080 draws the end limits of a picked travel axis as upright flags on the runway (1760b-hoist-3d-travel-limits-1920) | Simulate | 1920x1080 | pass | - | 2 |
| Hoist in 3D follows a closed-loop winch of Drive run: the hook rises with the winch and the line under the controls says so (1767-winch-in-3d) | Simulate | 1366x768 | pass | - | 3 |
| Hoist in 3D follows a closed-loop winch of Drive run: the hook rises with the winch and the line under the controls says so (1767b-winch-in-3d-1920) | Simulate | 1920x1080 | pass | - | 3 |
| The Travel drive rows of the motor sheet and the Hoist in 3D status line show the brake, the wind and the grip (1791-travel-sheet-and-3d) | Simulate | 1366x768 | pass | - | 4 |
| At 1920 the Travel drive rows of the motor sheet and the Hoist in 3D status line show the brake, the wind and the grip (1791b-travel-sheet-and-3d-1920) | Simulate | 1920x1080 | pass | - | 4 |
| Learn: the topic list on the left shows every topic at 1366x768, none under the buttons (180-learn-rail-all-topics) | Learn | 1366x768 | pass | F-011 | 2 |
| Learn: the topic list on the left shows every topic at 1366x768, none under the buttons (180-learn-rail-all-topics) | Learn | 1920x1080 | pass | - | 1 |
| 3D rail: Layers and Hide flyouts, 3D view pane, Section controls (18080-3d-layers-rail) | Layout | 1366x768 | pass | - | 5 |
| 3D rail: Layers and Hide flyouts, slim strip, Section controls (18080b-3d-layers-rail-1920) | Layout | 1920x1080 | pass | - | 5 |
| 3D and Cabinet have no floating chips: the 3D view pane and the tool strips are docked panes (18120-3d-no-floating-chips) | 3D | 1366x768 | pass | - | 6 |
| 3D and Cabinet have no floating chips: the 3D view pane and the tool strips are docked panes (18120-3d-no-floating-chips) | 3D | 1920x1080 | pass | - | 6 |
| Under 1100 wide the 3D view pane stays floating at the top left and clears the view cube (18121-3d-view-pane-narrow-window) | 3D | 1024x768 | pass | - | 2 |
| 3D Heat vents: before any run the openings show no measured flow and the panel says why (1815-3d-vents-no-run-wording) | 3D | 1366x768 | pass | - | 2 |
| 3D Heat vents: before any run the openings show no measured flow and the panel says why (1815-3d-vents-no-run-wording) | 3D | 1920x1080 | pass | - | 2 |
| 3D: a DIN rail lies on its crown with the open side out and slots in the crown (1850-3d-din-rail-open-side-out) | Cabinet | 1366x768 | pass | - | 3 |
| 3D: a DIN rail lies on its crown with the open side out and slots in the crown (1850b-3d-din-rail-open-side-out-1920) | Cabinet | 1920x1080 | pass | - | 3 |
| 3D Heat: add a fan inside the cabinet, the Fans inside section shows the row and the model label (1860-3d-fans-inside) | 3D | 1366x768 | pass | - | 2 |
| 3D Heat: add a fan inside the cabinet, the Fans inside section shows the row and the model label (1860b-3d-fans-inside-1920) | 3D | 1920x1080 | pass | - | 2 |
| 3D view: wheel zoom out keeps the scene in view, Place list and Esc, door stays reachable, empty state (186790-3d-navigation-and-editing-fixes) | 3D | 1366x768 | pass | - | 5 |
| 3D view: wheel zoom out keeps the scene in view, Place list and Esc, door stays reachable, empty state (186790-3d-navigation-and-editing-fixes) | 3D | 1920x1080 | pass | - | 5 |
| Wire ends: ring lug and sleeve text on a wire show in the Bench output crimp list (1869-wire-end-terminations) | Schematic | 1366x768 | pass | F-012 | 5 |
| Wire ends: ring lug and sleeve text on a wire show in the Bench output crimp list (1869b-wire-end-terminations-1920) | Schematic | 1920x1080 | pass | - | 4 |
| Docked forms: a long form, a short form and two at once open at a sensible height (1923-docked-forms-open-height) | Windows | 1366x768 | pass | F-013 | 4 |
| Docked forms: a long form, a short form and two at once open at a sensible height (1923-docked-forms-open-height) | Windows | 1920x1080 | pass | - | 3 |
| Docked forms: Rename terminals opens at a sensible height (1923-docked-rename-terminals) | Windows | 1366x768 | pass | - | 1 |
| Docked forms: Rename terminals opens at a sensible height (1923-docked-rename-terminals) | Windows | 1920x1080 | pass | F-014 | 2 |
| 3D Heat: Shell setup in Vents and fans, model words visible without hovering (19690-3d-heat-shell-setup) | 3D | 1366x768 | pass | - | 2 |
| 3D Heat: Shell setup in Vents and fans, model words visible without hovering (19690-3d-heat-shell-setup) | 3D | 1920x1080 | pass | - | 2 |
| Add DIN rail and Add duct never land on devices and say when there is no room (20101-add-rail-and-duct-free-spot) | Cabinet | 1366x768 | pass | - | 4 |
| Add DIN rail and Add duct never land on devices and say when there is no room (20101-add-rail-and-duct-free-spot) | Cabinet | 1920x1080 | pass | - | 4 |
| Lesson walk: build-order-3d (every step, Do it for me or Next) (202-learn-build-order-3d) | Learn | 1366x768 | pass | F-015, F-016, F-017 | 11 |
| Lesson walk: build-order-3d (every step, Do it for me or Next) (202-learn-build-order-3d) | Learn | 1920x1080 | pass | - | 8 |
| Devices drawer: tick several devices and set their location in one step (2031-devices-drawer-tick-location) | Schematic | 1366x768 | pass | - | 2 |
| (wide) Devices drawer: tick several devices and set their location in one step (2032-devices-drawer-tick-location-wide) | Schematic | 1920x1080 | pass | - | 2 |
| Left rail on every workspace keeps its foot reachable (20900-rail-short-window) | Workspaces | 1366x768 | pass | - | 8 |
| Left rail on every workspace keeps its foot reachable (20900-rail-short-window) | Workspaces | 1920x1080 | pass | - | 8 |
| Left rail at 900x600 keeps its foot reachable (20901-rail-short-window-900) | Workspaces | 900x600 | pass | F-018, F-019, F-020, F-021, F-022, F-023, F-024 | 16 |
| Preferences docked beside the Inspector: every section and Done in view, Esc closes (1366x768) (2492-prefs-docked-inspector) | Layout | 1366x768 | pass | - | 1 |
| Devices drawer stays open and docked under the canvas when the window is resized (2495-drawer-resize) | Layout | 1366x768 | pass | - | 3 |
| Devices drawer stays open and docked under the canvas when the window is resized (2495-drawer-resize) | Layout | 1920x1080 | pass | - | 3 |
| Cabinet plate: EMC findings the engine gives no place (motor cable shield, pigtail) are marked at their drive and pigtail end (300-emc-unplaced-findings-marked) | Cabinet | 1366x768 | pass | - | 5 |
| Cabinet plate (1920x1080): EMC findings the engine gives no place (motor cable shield, pigtail) are marked at their drive and pigtail end (301-emc-unplaced-findings-marked-1920) | Cabinet | 1920x1080 | pass | - | 5 |
| 3D: the drill cue marks new plate holes (run with KOPERCAD_MOTION=hold; still under the harness) (307-drill-cue-3d) | 3D | 1366x768 | pass | - | 2 |
| 3D: the drill cue marks new plate holes (run with KOPERCAD_MOTION=hold; still under the harness) (307-drill-cue-3d) | 3D | 1920x1080 | pass | - | 2 |
| Cable runs in 3D: Wire runs list, Run card, lit path (31-cable-runs-3d) | 3D | 1366x768 | fail | F-025 | 4 |
| Cable runs in 3D: Wire runs list, Run card, lit path (31-cable-runs-3d) | 3D | 1920x1080 | fail | F-026 | 4 |
| 3D view: metal finish on the plate and rails, and the switch back to flat colours (1920x1080) (341-3d-metal-finish-1920) | 3D | 1920x1080 | pass | - | 5 |
| 3D view: metal finish on the plate and rails, and the switch back to flat colours (1366x768) (341-3d-metal-finish) | 3D | 1366x768 | pass | - | 5 |
| 3D view: Build order steps from the plate to the wires (342-3d-build-order) | 3D | 1366x768 | pass | - | 9 |
| 3D view: Build order steps from the plate to the wires (342-3d-build-order) | 3D | 1920x1080 | pass | - | 9 |
| 3D view: a part picked in the Cabinet is framed when the 3D view opens (343-3d-fly-to-selection) | 3D | 1366x768 | pass | - | 2 |
| 3D view: first-time walk (open, navigate, layers, dimensions, clearance, section, door, saved views) (40-3d-walk) | 3D | 1366x768 | pass | - | 7 |
| 3D view: first-time walk (open, navigate, layers, dimensions, clearance, section, door, saved views) (40-3d-walk) | 3D | 1920x1080 | pass | - | 7 |
| Cooling what-if from the Cabinet Heat strip opens in 3D (402-cabinet-whatif-button-leads-to-3d) | Cabinet | 1366x768 | pass | - | 2 |
| 3D view: front view, select a device, dimensions and clearance zone (41-3d-select-clearance) | 3D | 1366x768 | fail | F-027 | 2 |
| 3D view: Build order lights the plate at the start and the wires at the end (410-3d-build-order-plate-and-wires) | 3D | 1366x768 | pass | - | 4 |
| 3D view: Build order lights the plate at the start and the wires at the end (410-3d-build-order-plate-and-wires) | 3D | 1920x1080 | pass | - | 4 |
| 3D view: Heat panel, Simulate, verdict and pinned hot-spot labels (42-3d-heat) | 3D | 1366x768 | pass | - | 4 |
| 3D view: Heat panel, Simulate, verdict and pinned hot-spot labels (42-3d-heat) | 3D | 1920x1080 | pass | - | 4 |
| 3D view: Open door frames the cabinet with the door open (43-3d-door) | 3D | 1366x768 | pass | - | 3 |
| 3D view: Open door frames the cabinet with the door open (43-3d-door) | 3D | 1920x1080 | pass | - | 3 |
| 3D view: select a device, nudge, rotate, undo (44-3d-edit-device) | 3D | 1366x768 | fail | F-028, F-029 | 4 |
| EMC fix-it: the previewed fix drawn before and after in the 3D EMC view (440-emc-fixit-before-after-3d) | 3D | 1366x768 | pass | F-030, F-031 | 5 |
| EMC fix-it: the previewed fix drawn before and after in the 3D EMC view (440-emc-fixit-before-after-3d) | 3D | 1920x1080 | pass | - | 3 |
| EMC fix-it: a shield fix drawn before and after on the Shields layer in 3D (443-emc-fixit-before-after-shield-3d) | 3D | 1366x768 | pass | F-032, F-033 | 5 |
| EMC fix-it: a shield fix drawn before and after on the Shields layer in 3D (443-emc-fixit-before-after-shield-3d) | 3D | 1920x1080 | pass | - | 3 |
| 3D view: Measure from the toolbar, two points, the distance card (45-3d-measure) | 3D | 1366x768 | pass | - | 2 |
| 3D view: section plane and hide / show all (46-3d-section-hide) | 3D | 1366x768 | pass | - | 3 |
| 3D view: section plane and hide / show all (46-3d-section-hide) | 3D | 1920x1080 | pass | - | 3 |
| 3D view: Place a device list opens under the toolbar (47-3d-place-device) | 3D | 1366x768 | pass | - | 1 |
| 3D view: select a device and duplicate it, then undo (48-3d-duplicate) | 3D | 1366x768 | pass | - | 2 |
| 3D view: type a position, then drag a device across the plate, undo both (49-3d-position-drag) | 3D | 1366x768 | fail | F-034, F-035, F-036 | 6 |
| 3D Heat: hold the colour range, then go back to Auto (50-3d-heat-scale) | 3D | 1366x768 | pass | - | 3 |
| 3D Heat: hold the colour range, then go back to Auto (50-3d-heat-scale) | 3D | 1920x1080 | pass | - | 3 |
| 3D view at 1024 wide: the toolbar wraps and leaves the view cube clear (51-3d-narrow-toolbar) | 3D | 1024x768 | pass | - | 1 |
| 3D view: a maker model that came lying down is turned and the turn is kept (52-3d-model-turn) | 3D | 1366x768 | pass | - | 3 |
| 3D view at 1920x1080: a maker model that came lying down is turned and the turn is kept (53-3d-model-turn-1920) | 3D | 1920x1080 | pass | - | 3 |
| A toast stands above the tool dock, never over it (55-toast-clear-of-dock) | Layout | 1366x768 | pass | - | 1 |
| A toast stands above the tool dock, never over it (55-toast-clear-of-dock) | Layout | 1920x1080 | pass | - | 1 |
| 3D view: ducts are drawn slotted, zoomed to one duct, and the Layers toggle makes them solid (58-3d-slotted-ducts) | 3D | 1366x768 | pass | - | 5 |
| Cabinet toolbar: a project with two panels fits at 1366 wide (58-cabinet-toolbar-two-panels-1366) | Cabinet | 1366x768 | pass | - | 1 |
| Cabinet toolbar: a project with two panels fits at 1366 wide (58-cabinet-toolbar-two-panels-1366) | Cabinet | 1920x1080 | pass | - | 1 |
| 3D view: ducts are drawn slotted, zoomed to one duct, and the Layers toggle makes them solid (59-3d-slotted-ducts-1920) | 3D | 1920x1080 | pass | - | 5 |
| New project from the 3D workspace shows the schematic, not the greyed 3D tab (630-ctrl-n-from-3d-shows-schematic) | Workspaces | 1366x768 | fail | F-037, F-038 | 3 |
| New project from the 3D workspace shows the schematic, not the greyed 3D tab (630-ctrl-n-from-3d-shows-schematic) | Workspaces | 1920x1080 | fail | F-039, F-040 | 3 |
| The Issues list opens beside a left-hand window, not over its edge (635-issues-flyout-leaves-the-left-window-readable) | Windows | 1366x768 | pass | - | 1 |
| The Issues list opens beside a left-hand window, not over its edge (635-issues-flyout-leaves-the-left-window-readable) | Windows | 1920x1080 | pass | - | 1 |
| 3D view: Move is off by default, so a plain drag cannot move a duct through the wall (637-3d-move-off-by-default) | 3D | 1366x768 | pass | - | 3 |
| Drawer toolbars: the strip edits and cable rows are in the drawers, not in Draw (728-drawer-toolbars) | Terminals | 1366x768 | pass | - | 3 |
| Drawer toolbars: the strip edits and cable rows are in the drawers, not in Draw (728-drawer-toolbars) | Terminals | 1920x1080 | pass | - | 3 |
| Tool rail: tools, Connect flyout, expand, panels zone (Schematic) (730-tool-rail) | Layout | 1366x768 | pass | - | 4 |
| Tool rail at 1920x1080: tools, Connect flyout, expand, panels zone (Schematic) (730b-tool-rail-1920) | Layout | 1920x1080 | pass | F-041 | 5 |
| Lesson walk after the rail: wiring-modes (every step, Do it for me or Next) (731-learn-wiring-modes-rail) | Learn | 1366x768 | pass | - | 8 |
| Lesson walk after the rail: wiring-modes (every step, Do it for me or Next) (731-learn-wiring-modes-rail) | Learn | 1920x1080 | pass | - | 8 |
| Lesson walk after the rail: placing-parts (every step, Do it for me or Next) (732-learn-placing-parts-rail) | Learn | 1366x768 | pass | - | 11 |
| Lesson walk after the rail: placing-parts (every step, Do it for me or Next) (732-learn-placing-parts-rail) | Learn | 1920x1080 | pass | - | 11 |
| Lesson walk after the rail: potentials (every step, Do it for me or Next) (733-learn-potentials-rail) | Learn | 1366x768 | pass | - | 7 |
| Lesson walk after the rail: potentials (every step, Do it for me or Next) (733-learn-potentials-rail) | Learn | 1920x1080 | pass | - | 7 |
| Lesson walk after the rail: generated-pages (every step, Do it for me or Next) (734-learn-generated-pages-rail) | Learn | 1366x768 | pass | - | 10 |
| Lesson walk after the rail: generated-pages (every step, Do it for me or Next) (734-learn-generated-pages-rail) | Learn | 1920x1080 | pass | - | 10 |
| Lesson walk after the rail: cross-references (every step, Do it for me or Next) (735-learn-cross-references-rail) | Learn | 1366x768 | pass | - | 7 |
| Lesson walk after the rail: cross-references (every step, Do it for me or Next) (735-learn-cross-references-rail) | Learn | 1920x1080 | pass | - | 7 |
| A wire under way: the tool rail stays put and Select still works (736-wire-with-the-rail) | Schematic | 1366x768 | fail | F-042 | 5 |
| 3D view stays framed when the Navigator opens (7381-3d-refit-after-dock) | Layout | 1366x768 | pass | - | 2 |
| 3D view stays framed when the Navigator opens (7381-3d-refit-after-dock) | Layout | 1920x1080 | pass | - | 2 |
| 3D toolbar stays clear of the view cube with the Navigator open (7382-3d-toolbar-clears-cube) | Layout | 1366x768 | pass | - | 1 |
| 3D toolbar stays clear of the view cube with the Navigator open (7382-3d-toolbar-clears-cube) | Layout | 1920x1080 | pass | - | 1 |
| Reports and Commissioning rails (left edge) (7400-reports-commissioning-rails) | Layout | 1366x768 | pass | - | 5 |
| Reports and Commissioning rails (left edge) (7400-reports-commissioning-rails) | Layout | 1920x1080 | pass | - | 5 |
| Docked windows stack from the top: windows open in the right strip, fold and unfold in place, order stays (3d, 1366x768) (7440-dock-stack-top-3d-1366) | Windows | 1366x768 | pass | F-043, F-044, F-045, F-046, F-047 | 10 |
| Docked windows stack from the top: windows open in the right strip, fold and unfold in place, order stays (3d, 1920x1080) (7440-dock-stack-top-3d-1920) | Windows | 1920x1080 | pass | F-048, F-049, F-050, F-051, F-052 | 10 |
| Docked windows stack from the top: windows open in the right strip, fold and unfold in place, order stays (cabinet, 1366x768) (7440-dock-stack-top-cabinet-1366) | Windows | 1366x768 | pass | F-053, F-054, F-055, F-056 | 8 |
| Docked windows stack from the top: windows open in the right strip, fold and unfold in place, order stays (cabinet, 1920x1080) (7440-dock-stack-top-cabinet-1920) | Windows | 1920x1080 | pass | F-057, F-058, F-059, F-060 | 8 |
| Docked windows stack from the top: windows open in the right strip, fold and unfold in place, order stays (schematic, 1366x768) (7440-dock-stack-top-schematic-1366) | Windows | 1366x768 | pass | F-061, F-062, F-063, F-064 | 8 |
| Docked windows stack from the top: windows open in the right strip, fold and unfold in place, order stays (schematic, 1920x1080) (7440-dock-stack-top-schematic-1920) | Windows | 1920x1080 | pass | F-065, F-066, F-067, F-068 | 8 |
| 3D view: click on the problem triangle of -K1 opens Locate and Waive (7600-3d-flag-popover-1366x768) | 3D | 1366x768 | pass | - | 2 |
| 3D view: Section on shows X Y Z, Flip and the slider (both sizes) (7601-3d-section-controls) | 3D | 1366x768 | pass | - | 1 |
| 3D view: Section on shows X Y Z, Flip and the slider (both sizes) (7601-3d-section-controls) | 3D | 1920x1080 | pass | - | 1 |
| 3D view: every Align and spread button stays in reach (both sizes) (7602-3d-align-strip-reach) | 3D | 1366x768 | pass | - | 1 |
| 3D view: every Align and spread button stays in reach (both sizes) (7602-3d-align-strip-reach) | 3D | 1920x1080 | pass | - | 1 |
| 3D view: click on the problem triangle of -K1 opens Locate and Waive (7603-3d-flag-popover-1920x1080) | 3D | 1920x1080 | pass | - | 2 |
| View > 3D opens inside the window and its last row is reachable (7604-3d-view-submenu-1366x768) | 3D | 1366x768 | pass | - | 2 |
| The Layers flyout counts the maker models (7605-3d-layers-maker-models-1366x768) | 3D | 1366x768 | pass | - | 1 |
| The Layers flyout counts the maker models (7605-3d-layers-maker-models-1366x768) | 3D | 1920x1080 | pass | - | 1 |
| A typed Position value that leaves the plate is refused (7606-3d-position-off-plate-1366x768) | 3D | 1366x768 | pass | - | 1 |
| 3D Place: a click off the plate drops nothing and says so (7611-3d-place-off-plate-1366x768) | 3D | 1366x768 | pass | - | 1 |
| 3D Place: a click off the plate drops nothing and says so (7612-3d-place-off-plate-1920x1080) | 3D | 1920x1080 | pass | - | 1 |
| 3D Wire-it: the card shows its legend, slider and Next not run (7620-3d-wire-it-card-fits-1366x768) | 3D | 1366x768 | pass | - | 1 |
| 3D Wire-it: the card shows its legend, slider and Next not run (7620-3d-wire-it-card-fits-1366x768) | 3D | 1920x1080 | pass | - | 1 |
| 3D: a problem triangle is reachable by keyboard (Shift+Tab, Enter opens its popover) (7621-3d-flag-by-keyboard-1366x768) | 3D | 1366x768 | pass | - | 2 |
| 3D: a problem triangle is reachable by keyboard (Shift+Tab, Enter opens its popover) (7621-3d-flag-by-keyboard-1366x768) | 3D | 1920x1080 | pass | - | 2 |
| 3D: a maker model three times too big is marked and the Position box says so (7630-3d-model-size-mismatch-1366x768) | 3D | 1366x768 | pass | - | 1 |
| 3D: a maker model of the right size carries no size note (7631-3d-model-size-matches-1366x768) | 3D | 1366x768 | pass | - | 1 |
| 3D: a maker model three times too big is marked and the Position box says so (7632-3d-model-size-mismatch-1920x1080) | 3D | 1920x1080 | pass | - | 1 |
| 3D: a maker model of the right size carries no size note (7633-3d-model-size-matches-1920x1080) | 3D | 1920x1080 | pass | - | 1 |
| 3D 1366x768: Ctrl+Z takes back a maker model's turn, Ctrl+Y puts it back (7640-3d-model-turn-undo-1366x768) | 3D | 1366x768 | pass | - | 2 |
| 3D 1920x1080: Ctrl+Z takes back a maker model's turn, Ctrl+Y puts it back (7641-3d-model-turn-undo-1920x1080) | 3D | 1920x1080 | pass | - | 2 |
| A typed rail Left that leaves the plate is refused (7660-rail-card-off-plate-1366x768) | 3D | 1366x768 | pass | - | 1 |
| A typed duct Left that leaves the plate is refused (7661-rail-card-off-plate-1920x1080) | 3D | 1920x1080 | pass | - | 1 |
| 3D Heat vents: the row under the pointer marks its wall in the cabinet (77-3d-heat-vents-hover) | 3D | 1366x768 | pass | F-069 | 4 |
| Cabinet rail: rows, expand, panels zone (770-cabinet-rail) | Layout | 1366x768 | pass | - | 2 |
| Cabinet rail: rows, expand, panels zone (770-cabinet-rail) | Layout | 1920x1080 | pass | - | 2 |
| 3D rail: rows, expand, Align flyout, chip stays clear (771-3d-rail) | Layout | 1366x768 | pass | - | 3 |
| 3D rail: rows, expand, Align flyout, chip stays clear (771-3d-rail) | Layout | 1920x1080 | pass | - | 3 |
| Cabinet: a device dragged near its rail clips onto it by its centre, one dragged away leaves it (79-cabinet-rail-snap) | Cabinet | 1366x768 | pass | - | 5 |
| Cabinet: a plan made before rails ran through the device middles lists its devices as off the rail's middle (86-device-off-rail-centre) | Cabinet | 1366x768 | pass | F-070 | 5 |
| Cabinet (1920x1080): Centre rails on devices puts each rail through the middle of its devices without moving them (87-centre-rails-on-devices-1920) | Cabinet | 1920x1080 | pass | F-071 | 5 |
| Cabinet: Centre rails on devices puts each rail through the middle of its devices without moving them (87-centre-rails-on-devices) | Cabinet | 1366x768 | fail | F-072, F-073 | 6 |
| Terminals drawer: the toolbar is one row, so the strip keeps its rows (9202-terminals-toolbar-one-row) | Terminals | 1366x768 | pass | - | 5 |
| Terminals drawer: the toolbar is one row at 1920x1080 too (9203-terminals-toolbar-one-row-1920) | Terminals | 1920x1080 | pass | - | 5 |
| 3D view: device problem and refused copy are triangles (1366x768) (9430-3d-flag-on-device-1366x768) | 3D | 1366x768 | pass | - | 3 |
| 3D view: device problem and refused copy are triangles (1920x1080) (9431-3d-flag-on-device-1920x1080) | 3D | 1920x1080 | fail | F-074, F-075, F-076, F-077 | 8 |
| 3D shell and door follow the chosen enclosure (spec a, synthetic) (95101-3d-shell-spec-a) | Cabinet | 1366x768 | pass | - | 3 |
| 3D shell and door follow the chosen enclosure (spec a, synthetic) (95101b-3d-shell-spec-a-1920) | Cabinet | 1920x1080 | pass | - | 3 |
| 3D shell and door follow the chosen enclosure (spec b, synthetic) (95102-3d-shell-spec-b) | Cabinet | 1366x768 | pass | - | 3 |
| 3D shell and door follow the chosen enclosure (spec b, synthetic) (95102b-3d-shell-spec-b-1920) | Cabinet | 1920x1080 | pass | - | 3 |
| 3D view: EMC view of the drive example (classes, keep-clear bands, hot spots, card, legend, light look) (96-3d-emc) | 3D | 1366x768 | pass | - | 4 |
| 3D view: EMC view of the drive example (classes, keep-clear bands, hot spots, card, legend, light look) (96-3d-emc) | 3D | 1920x1080 | pass | - | 4 |
| Docked windows: macros, wire numbering, enclosure size and enclosure list reach their buttons (9941-docked-windows-reach-their-buttons) | Windows | 1366x768 | pass | F-078, F-079, F-080 | 9 |
| Docked windows: macros, wire numbering, enclosure size and enclosure list reach their buttons (9941-docked-windows-reach-their-buttons) | Windows | 1920x1080 | pass | F-081 | 7 |
| Docked windows: EPLAN import, rails and ducts, terminal rename, 3D align strip and calculations stay on screen (9942-docked-windows-import-rails-3d-strip) | Windows | 1366x768 | pass | - | 4 |
| Docked windows: EPLAN import, rails and ducts, terminal rename, 3D align strip and calculations stay on screen (9942-docked-windows-import-rails-3d-strip) | Windows | 1920x1080 | pass | F-082 | 5 |
| Docked Macros, Place from a list and Edit macro parameters reach their buttons (9944-docked-macro-panes-reach-their-buttons) | Windows | 1366x768 | pass | F-083, F-084 | 5 |
| Docked Macros, Place from a list and Edit macro parameters reach their buttons (9944-docked-macro-panes-reach-their-buttons) | Windows | 1920x1080 | pass | F-085, F-086 | 5 |
| Cables drawer: a part row clicked in the picker assigns the part at 1366x768 (9945-cables-drawer-part-row-assigns) | Cables | 1366x768 | pass | - | 3 |
| Cables drawer: a part row clicked in the picker assigns the part at 1366x768 (9945-cables-drawer-part-row-assigns) | Cables | 1920x1080 | pass | F-087 | 4 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | 3D | 1920x1080 | step failed: click_text "Grille, high on the right wall" |  |
| F-002 | S4 | Windows | 1920x1080 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-003 | S4 | Windows | 1920x1080 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-004 | S4 | Windows | 1920x1080 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-005 | S3 | Windows | 1920x1080 | `Check against` is on screen |  |
| F-006 | S4 | Windows | 1366x768 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-007 | S3 | 3D | 1366x768 | `Magnetic field of the drawn currents` not on screen |  |
| F-008 | S3 | 3D | 1920x1080 | `Magnetic field of the drawn currents` not on screen |  |
| F-009 | S4 | Cabinet | 1920x1080 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-010 | S4 | Cabinet | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-011 | S4 | Learn | 1366x768 | 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-012 | S4 | Schematic | 1366x768 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-013 | S4 | Windows | 1366x768 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-014 | S4 | Windows | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-015 | S4 | Learn | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-016 | S4 | Learn | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-017 | S4 | Learn | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-018 | S4 | Workspaces | 900x600 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-019 | S4 | Workspaces | 900x600 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-020 | S4 | Workspaces | 900x600 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-021 | S4 | Workspaces | 900x600 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-022 | S4 | Workspaces | 900x600 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-023 | S4 | Workspaces | 900x600 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-024 | S4 | Workspaces | 900x600 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-025 | S3 | 3D | 1366x768 | step failed: click_text "4   682 mm" |  |
| F-026 | S3 | 3D | 1920x1080 | step failed: click_text "4   682 mm" |  |
| F-027 | S3 | 3D | 1366x768 | `Space above` not on screen |  |
| F-028 | S3 | 3D | 1366x768 | `Space above` not on screen |  |
| F-029 | S3 | 3D | 1366x768 | step failed: click_text Rotate |  |
| F-030 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-031 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-032 | S4 | 3D | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-033 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-034 | S3 | 3D | 1366x768 | `Top left from the plate` not on screen |  |
| F-035 | S3 | 3D | 1366x768 | `150, 210 mm` not on screen |  |
| F-036 | S3 | 3D | 1366x768 | `55, 210 mm` not on screen |  |
| F-037 | S3 | Workspaces | 1366x768 | `Set a mounting plate in the Cabinet` is on screen |  |
| F-038 | S3 | Workspaces | 1366x768 | `Press Q to place a symbol` not on screen |  |
| F-039 | S3 | Workspaces | 1920x1080 | `Set a mounting plate in the Cabinet` is on screen |  |
| F-040 | S3 | Workspaces | 1920x1080 | `Press Q to place a symbol` not on screen |  |
| F-041 | S4 | Layout | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-042 | S3 | Schematic | 1366x768 | `Esc or right-click cancels` not on screen |  |
| F-043 | S4 | Windows | 1366x768 | 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-044 | S4 | Windows | 1366x768 | 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-045 | S4 | Windows | 1366x768 | 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-046 | S4 | Windows | 1366x768 | 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-047 | S4 | Windows | 1366x768 | 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-048 | S4 | Windows | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-049 | S4 | Windows | 1920x1080 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-050 | S4 | Windows | 1920x1080 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-051 | S4 | Windows | 1920x1080 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-052 | S4 | Windows | 1920x1080 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-053 | S4 | Windows | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-054 | S4 | Windows | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-055 | S4 | Windows | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-056 | S4 | Windows | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-057 | S4 | Windows | 1920x1080 | 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-058 | S4 | Windows | 1920x1080 | 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-059 | S4 | Windows | 1920x1080 | 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-060 | S4 | Windows | 1920x1080 | 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-061 | S4 | Windows | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-062 | S4 | Windows | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-063 | S4 | Windows | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-064 | S4 | Windows | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-065 | S4 | Windows | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-066 | S4 | Windows | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-067 | S4 | Windows | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-068 | S4 | Windows | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-069 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-070 | S4 | Cabinet | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-071 | S4 | Cabinet | 1920x1080 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-072 | S4 | Cabinet | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-073 | S3 | Cabinet | 1366x768 | `devices unmoved` not on screen |  |
| F-074 | S3 | 3D | 1920x1080 | `No room for a copy` not on screen |  |
| F-075 | S3 | 3D | 1920x1080 | `Locate` not on screen |  |
| F-076 | S3 | 3D | 1920x1080 | `Waive` not on screen |  |
| F-077 | S3 | 3D | 1920x1080 | step failed: click_text Locate Button |  |
| F-078 | S4 | Windows | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-079 | S4 | Windows | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-080 | S4 | Windows | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-081 | S4 | Windows | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-082 | S4 | Windows | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-083 | S4 | Windows | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-084 | S4 | Windows | 1366x768 | 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-085 | S4 | Windows | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-086 | S4 | Windows | 1920x1080 | 10 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |
| F-087 | S4 | Cables | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) |  |

### F-001 S3 step failed: click_text "Grille, high on the right wall"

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

![F-001]()

### F-002 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1133-docked-panels-share-an-edge-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click 585 312`
4. `wait 40`
5. `click 1863 112`
6. `wait 30`
7. `key ctrl+k`
8. `wait 4`
9. `text review notes`
10. `wait 6`
11. `key Enter`
12. `wait 30`
13. `click 1573 112`
14. `wait 30`
15. `expect "No notes yet"`
16. `shot two-panes`
17. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over ''; '=A1+CAB-K1' over 'Open 0'; '=A1+CAB-K1' over 'Resolved 0'; '=A1+CAB-K1' over 'All 0'; '=A1+CAB-K1' over ' Note'

![F-002]()

### F-003 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1133-docked-panels-share-an-edge-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click 585 312`
4. `wait 40`
5. `click 1863 112`
6. `wait 30`
7. `key ctrl+k`
8. `wait 4`
9. `text review notes`
10. `wait 6`
11. `key Enter`
12. `wait 30`
13. `click 1573 112`
14. `wait 30`
15. `expect "No notes yet"`
16. `shot two-panes`
17. `check_layout`
18. `drag 1760 546 1760 700`
19. `wait 20`
20. `shot divider-moved`
21. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over ''; '=A1+CAB-K1' over 'Open 0'; '=A1+CAB-K1' over 'Resolved 0'; '=A1+CAB-K1' over 'All 0'; '=A1+CAB-K1' over ' Note'

![F-003]()

### F-004 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1133-docked-panels-share-an-edge-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click 585 312`
4. `wait 40`
5. `click 1863 112`
6. `wait 30`
7. `key ctrl+k`
8. `wait 4`
9. `text review notes`
10. `wait 6`
11. `key Enter`
12. `wait 30`
13. `click 1573 112`
14. `wait 30`
15. `expect "No notes yet"`
16. `shot two-panes`
17. `check_layout`
18. `drag 1760 546 1760 700`
19. `wait 20`
20. `shot divider-moved`
21. `check_layout`
22. `double_click 1760 700`
23. `wait 20`
24. `shot divider-reset`
25. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over ''; '=A1+CAB-K1' over 'Open 0'; '=A1+CAB-K1' over 'Resolved 0'; '=A1+CAB-K1' over 'All 0'; '=A1+CAB-K1' over ' Note'

![F-004]()

### F-005 S3 `Check against` is on screen

Scenario `1141-command-window-docks-right-and-folds-1920` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `key ctrl+k`
4. `wait 4`
5. `text standards check`
6. `wait 6`
7. `key Enter`
8. `wait 40`
9. `expect "Check against"`
10. `shot docked-open`
11. `check_layout`
12. `click 1615 72`
13. `wait 30`
14. `expect_not "Check against"`

- Expected: nothing containing `Check against`
- Saw: found in the widget tree

![F-005]()

### F-006 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1151-four-windows-docked-at-once` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `key ctrl+k`
4. `wait 4`
5. `text standards check`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `key ctrl+k`
10. `wait 4`
11. `text electrical inputs`
12. `wait 6`
13. `key Enter`
14. `wait 30`
15. `key ctrl+k`
16. `wait 4`
17. `text wire numbering`
18. `wait 6`
19. `key Enter`
20. `wait 30`
21. `key ctrl+k`
22. `wait 6`
23. `text ask claude`
24. `wait 8`
25. `key Enter`
26. `wait 40`
27. `shot four-windows`
28. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Save as web page' over '400'; '' over 'p1.1'; 'Help' over 'p1.1'

![F-006]()

### F-007 S3 `Magnetic field of the drawn currents` not on screen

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

![F-007]()

### F-008 S3 `Magnetic field of the drawn currents` not on screen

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

![F-008]()

### F-009 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-009]()

### F-010 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-010]()

### F-011 S4 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `180-learn-rail-all-topics` at 1366x768. Kind: layout-maybe.

Steps:

1. `click_text "Learn…"`
2. `wait 15`
3. `expect "Machines"`
4. `shot learn-rail`
5. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'New project' over 'Panel builder'; 'New project' over 'Project lead'; 'Open project…' over 'From loops to a machine'; 'Open example' over 'Start here'; 'Open example' over 'Circuits'

![F-011]()

### F-012 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1869-wire-end-terminations` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click 24 82`
4. `wait 5`
5. `click 358 293`
6. `wait 15`
7. `expect "Wire ends"`
8. `expect "Sleeve text"`
9. `expect "End A"`
10. `shot inspector-wire-ends`
11. `check_layout`
12. `click_text Proposed #1`
13. `wait 5`
14. `click_text "Ring lug"`
15. `wait 8`
16. `click 1192 368`
17. `text M5`
18. `key Tab`
19. `wait 5`
20. `click 1146 422`
21. `text L1.1-U`
22. `key Tab`
23. `wait 8`
24. `shot ring-m5-and-sleeve-set`
25. `check_layout`
26. `click_text Reports #1`
27. `wait 5`
28. `click_text "Bench output..."`
29. `wait 20`
30. `scroll 1200 300 -300`
31. `wait 5`
32. `click_text Ferrules`
33. `wait 40`
34. `expect "Lugs to crimp"`
35. `expect "Ring lug M5"`
36. `scroll 1200 300 -600`
37. `wait 10`
38. `shot lugs-to-crimp`
39. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Print for the bench'; '' over 'Help'; '' over 'More'

![F-012]()

### F-013 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1923-docked-forms-open-height` at 1366x768. Kind: layout-maybe.

Steps:

1. `fresh`
2. `key ctrl+n`
3. `wait 20`
4. `key ctrl+k`
5. `wait 4`
6. `text add plc card`
7. `wait 6`
8. `key Enter`
9. `wait 30`
10. `shot a-long-form-add-plc-card`
11. `click_text "Cancel"`
12. `wait 15`
13. `key ctrl+k`
14. `wait 4`
15. `text new pages`
16. `wait 6`
17. `key Enter`
18. `wait 30`
19. `shot b-short-form-new-crane-project`
20. `key ctrl+k`
21. `wait 4`
22. `text add plc card`
23. `wait 6`
24. `key Enter`
25. `wait 30`
26. `shot c-two-docked-at-once`
27. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'IEC 61131' over ''; 'Add card' over '1'; 'Add card' over '2'

![F-013]()

### F-014 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1923-docked-rename-terminals` at 1920x1080. Kind: layout-maybe.

Steps:

1. `key ctrl+k`
2. `wait 4`
3. `text terminal strips`
4. `wait 6`
5. `key Enter`
6. `wait 40`
7. `try click_text "Next"`
8. `wait 20`
9. `try click_text "Do it for me"`
10. `wait 30`
11. `try click_text "Do it for me"`
12. `wait 30`
13. `try click_text "Do it for me"`
14. `wait 30`
15. `try click_text "Do it for me"`
16. `wait 30`
17. `try click_text "Next"`
18. `wait 20`
19. `try click_text "Do it for me"`
20. `wait 30`
21. `key ctrl+k`
22. `wait 4`
23. `text rename terminals`
24. `wait 8`
25. `key Enter`
26. `wait 30`
27. `expect "Nothing matches yet"`
28. `shot d-rename-terminals`
29. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: ' Restart lesson' over ''

![F-014]()

### F-015 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `202-learn-build-order-3d` at 1366x768. Kind: layout-maybe.

Steps:

1. `key ctrl+k`
2. `wait 4`
3. `text build order`
4. `wait 6`
5. `click_text "Build order: watch the cabinet go together"`
6. `wait 40`
7. `shot 01-open-3d`
8. `check_layout`
9. `try click_text "Do it for me"`
10. `wait 30`
11. `shot 02-start`
12. `check_layout`
13. `try click_text "Do it for me"`
14. `wait 30`
15. `shot 03-next`
16. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Open door' over ' Restart lesson'

![F-015]()

### F-016 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `202-learn-build-order-3d` at 1366x768. Kind: layout-maybe.

Steps:

1. `key ctrl+k`
2. `wait 4`
3. `text build order`
4. `wait 6`
5. `click_text "Build order: watch the cabinet go together"`
6. `wait 40`
7. `shot 01-open-3d`
8. `check_layout`
9. `try click_text "Do it for me"`
10. `wait 30`
11. `shot 02-start`
12. `check_layout`
13. `try click_text "Do it for me"`
14. `wait 30`
15. `shot 03-next`
16. `check_layout`
17. `try click_text "Do it for me"`
18. `wait 30`
19. `shot 04-more`
20. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Views' over ' Restart lesson'

![F-016]()

### F-017 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `202-learn-build-order-3d` at 1366x768. Kind: layout-maybe.

Steps:

1. `key ctrl+k`
2. `wait 4`
3. `text build order`
4. `wait 6`
5. `click_text "Build order: watch the cabinet go together"`
6. `wait 40`
7. `shot 01-open-3d`
8. `check_layout`
9. `try click_text "Do it for me"`
10. `wait 30`
11. `shot 02-start`
12. `check_layout`
13. `try click_text "Do it for me"`
14. `wait 30`
15. `shot 03-next`
16. `check_layout`
17. `try click_text "Do it for me"`
18. `wait 30`
19. `shot 04-more`
20. `check_layout`
21. `try click_text "Do it for me"`
22. `wait 30`
23. `shot 05-back`
24. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Open door' over 'Help'; 'Views' over ' Restart lesson'

![F-017]()

### F-018 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20901-rail-short-window-900` at 900x600. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `shot schematic`
4. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Terminals' over 'Expand'; 'Cables' over 'Expand'

![F-018]()

### F-019 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20901-rail-short-window-900` at 900x600. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `shot schematic`
4. `check_layout`
5. `click 201 28`
6. `wait 30`
7. `shot cabinet`
8. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Vents and fans' over 'Expand'; 'Cabinet as table' over 'Expand'

![F-019]()

### F-020 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20901-rail-short-window-900` at 900x600. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `shot schematic`
4. `check_layout`
5. `click 201 28`
6. `wait 30`
7. `shot cabinet`
8. `check_layout`
9. `click 131 28`
10. `wait 20`
11. `click 243 28`
12. `wait 30`
13. `shot 3d`
14. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '3D statistics' over 'Expand'; '3D hints' over 'Expand'

![F-020]()

### F-021 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20901-rail-short-window-900` at 900x600. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `shot schematic`
4. `check_layout`
5. `click 201 28`
6. `wait 30`
7. `shot cabinet`
8. `check_layout`
9. `click 131 28`
10. `wait 20`
11. `click 243 28`
12. `wait 30`
13. `shot 3d`
14. `check_layout`
15. `click 131 28`
16. `wait 20`
17. `click 285 28`
18. `wait 30`
19. `shot reports`
20. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Help' over 'Plain layout'

![F-021]()

### F-022 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20901-rail-short-window-900` at 900x600. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `shot schematic`
4. `check_layout`
5. `click 201 28`
6. `wait 30`
7. `shot cabinet`
8. `check_layout`
9. `click 131 28`
10. `wait 20`
11. `click 243 28`
12. `wait 30`
13. `shot 3d`
14. `check_layout`
15. `click 131 28`
16. `wait 20`
17. `click 285 28`
18. `wait 30`
19. `shot reports`
20. `check_layout`
21. `click 131 28`
22. `wait 20`
23. `click 327 28`
24. `wait 30`
25. `shot commissioning`
26. `check_layout`
27. `click 131 28`
28. `wait 20`
29. `click_text Expand`
30. `wait 10`
31. `shot schematic-expanded`
32. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Terminals' over 'Collapse'; 'Cables' over 'Collapse'

![F-022]()

### F-023 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20901-rail-short-window-900` at 900x600. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `shot schematic`
4. `check_layout`
5. `click 201 28`
6. `wait 30`
7. `shot cabinet`
8. `check_layout`
9. `click 131 28`
10. `wait 20`
11. `click 243 28`
12. `wait 30`
13. `shot 3d`
14. `check_layout`
15. `click 131 28`
16. `wait 20`
17. `click 285 28`
18. `wait 30`
19. `shot reports`
20. `check_layout`
21. `click 131 28`
22. `wait 20`
23. `click 327 28`
24. `wait 30`
25. `shot commissioning`
26. `check_layout`
27. `click 131 28`
28. `wait 20`
29. `click_text Expand`
30. `wait 10`
31. `shot schematic-expanded`
32. `check_layout`
33. `click_text Cabinet #1`
34. `wait 30`
35. `shot cabinet-expanded`
36. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Vents and fans' over 'Collapse'; 'Cabinet as table' over 'Collapse'

![F-023]()

### F-024 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20901-rail-short-window-900` at 900x600. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `shot schematic`
4. `check_layout`
5. `click 201 28`
6. `wait 30`
7. `shot cabinet`
8. `check_layout`
9. `click 131 28`
10. `wait 20`
11. `click 243 28`
12. `wait 30`
13. `shot 3d`
14. `check_layout`
15. `click 131 28`
16. `wait 20`
17. `click 285 28`
18. `wait 30`
19. `shot reports`
20. `check_layout`
21. `click 131 28`
22. `wait 20`
23. `click 327 28`
24. `wait 30`
25. `shot commissioning`
26. `check_layout`
27. `click 131 28`
28. `wait 20`
29. `click_text Expand`
30. `wait 10`
31. `shot schematic-expanded`
32. `check_layout`
33. `click_text Cabinet #1`
34. `wait 30`
35. `shot cabinet-expanded`
36. `check_layout`
37. `click_text 3D`
38. `wait 30`
39. `shot 3d-expanded`
40. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '3D statistics' over 'Collapse'; '3D hints' over 'Collapse'

![F-024]()

### F-025 S3 step failed: click_text "4   682 mm"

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

![F-025]()

### F-026 S3 step failed: click_text "4   682 mm"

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

![F-026]()

### F-027 S3 `Space above` not on screen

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

![F-027]()

### F-028 S3 `Space above` not on screen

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

![F-028]()

### F-029 S3 step failed: click_text Rotate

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

![F-029]()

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

![F-030]()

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

![F-031]()

### F-032 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-032]()

### F-033 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-033]()

### F-034 S3 `Top left from the plate` not on screen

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

![F-034]()

### F-035 S3 `150, 210 mm` not on screen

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

![F-035]()

### F-036 S3 `55, 210 mm` not on screen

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

![F-036]()

### F-037 S3 `Set a mounting plate in the Cabinet` is on screen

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

![F-037]()

### F-038 S3 `Press Q to place a symbol` not on screen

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

![F-038]()

### F-039 S3 `Set a mounting plate in the Cabinet` is on screen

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

![F-039]()

### F-040 S3 `Press Q to place a symbol` not on screen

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

![F-040]()

### F-041 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `730b-tool-rail-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `shot rail-collapsed`
4. `check_layout`
5. `click 23 138`
6. `wait 8`
7. `shot connect-started`
8. `click 23 138`
9. `wait 8`
10. `shot connect-flyout`
11. `expect "Wire shape"`
12. `expect "Auto-connect pins that touch"`
13. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Drawn wires (0)' over 'Lines'

![F-041]()

### F-042 S3 `Esc or right-click cancels` not on screen

Scenario `736-wire-with-the-rail` at 1366x768. Kind: expect.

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
10. `try click_text "Motor starter DOL" Label`
11. `wait 10`
12. `click_text Place Button`
13. `wait 20`
14. `click 700 400`
15. `wait 5`
16. `shot rail-home`
17. `wait 10`
18. `shot rail-still`
19. `key w`
20. `wait 3`
21. `click 390 312`
22. `wait 5`
23. `shot wire-started-rail-stays`
24. `expect "Esc or right-click cancels"`

- Expected: a control or text containing `Esc or right-click cancels`
- Saw: not found in the widget tree

![F-042]()

### F-043 S4 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-3d-1366` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click_text 3D`
4. `wait 40`
5. `key ctrl+k`
6. `wait 4`
7. `text preferences`
8. `wait 6`
9. `key Enter`
10. `wait 40`
11. `key ctrl+k`
12. `wait 4`
13. `text standards check`
14. `wait 6`
15. `key Enter`
16. `wait 40`
17. `shot windows-open`
18. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Dark'; 'IEC 60204-1' over 'Help'; 'Electrical inputs...' over 'Compact'; 'Electrical inputs...' over 'Standard'; 'Calculations...' over 'Touch'

![F-043]()

### F-044 S4 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-3d-1366` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click_text 3D`
4. `wait 40`
5. `key ctrl+k`
6. `wait 4`
7. `text preferences`
8. `wait 6`
9. `key Enter`
10. `wait 40`
11. `key ctrl+k`
12. `wait 4`
13. `text standards check`
14. `wait 6`
15. `key Enter`
16. `wait 40`
17. `shot windows-open`
18. `check_layout`
19. `key ctrl+k`
20. `wait 4`
21. `text cooling what-if`
22. `wait 6`
23. `key Enter`
24. `wait 40`
25. `click 523 146`
26. `wait 30`
27. `shot cooling-docked`
28. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Dark'; 'IEC 60204-1' over 'Help'; 'Electrical inputs...' over 'Compact'; 'Electrical inputs...' over 'Standard'; 'Calculations...' over 'Touch'

![F-044]()

### F-045 S4 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-3d-1366` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click_text 3D`
4. `wait 40`
5. `key ctrl+k`
6. `wait 4`
7. `text preferences`
8. `wait 6`
9. `key Enter`
10. `wait 40`
11. `key ctrl+k`
12. `wait 4`
13. `text standards check`
14. `wait 6`
15. `key Enter`
16. `wait 40`
17. `shot windows-open`
18. `check_layout`
19. `key ctrl+k`
20. `wait 4`
21. `text cooling what-if`
22. `wait 6`
23. `key Enter`
24. `wait 40`
25. `click 523 146`
26. `wait 30`
27. `shot cooling-docked`
28. `check_layout`
29. `click 1061 72`
30. `wait 30`
31. `shot first-folded`
32. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Dark'; 'IEC 60204-1' over 'Help'; 'Electrical inputs...' over 'Compact'; 'Electrical inputs...' over 'Standard'; 'Calculations...' over 'Touch'

![F-045]()

### F-046 S4 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-3d-1366` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click_text 3D`
4. `wait 40`
5. `key ctrl+k`
6. `wait 4`
7. `text preferences`
8. `wait 6`
9. `key Enter`
10. `wait 40`
11. `key ctrl+k`
12. `wait 4`
13. `text standards check`
14. `wait 6`
15. `key Enter`
16. `wait 40`
17. `shot windows-open`
18. `check_layout`
19. `key ctrl+k`
20. `wait 4`
21. `text cooling what-if`
22. `wait 6`
23. `key Enter`
24. `wait 40`
25. `click 523 146`
26. `wait 30`
27. `shot cooling-docked`
28. `check_layout`
29. `click 1061 72`
30. `wait 30`
31. `shot first-folded`
32. `check_layout`
33. `click 1061 101`
34. `wait 30`
35. `shot two-folded`
36. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Dark'; 'IEC 60204-1' over 'Help'; 'Electrical inputs...' over 'Compact'; 'Electrical inputs...' over 'Standard'; 'Calculations...' over 'Touch'

![F-046]()

### F-047 S4 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-3d-1366` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click_text 3D`
4. `wait 40`
5. `key ctrl+k`
6. `wait 4`
7. `text preferences`
8. `wait 6`
9. `key Enter`
10. `wait 40`
11. `key ctrl+k`
12. `wait 4`
13. `text standards check`
14. `wait 6`
15. `key Enter`
16. `wait 40`
17. `shot windows-open`
18. `check_layout`
19. `key ctrl+k`
20. `wait 4`
21. `text cooling what-if`
22. `wait 6`
23. `key Enter`
24. `wait 40`
25. `click 523 146`
26. `wait 30`
27. `shot cooling-docked`
28. `check_layout`
29. `click 1061 72`
30. `wait 30`
31. `shot first-folded`
32. `check_layout`
33. `click 1061 101`
34. `wait 30`
35. `shot two-folded`
36. `check_layout`
37. `click 1061 72`
38. `wait 30`
39. `shot first-unfolded`
40. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Dark'; 'IEC 60204-1' over 'Help'; 'Electrical inputs...' over 'Compact'; 'Electrical inputs...' over 'Standard'; 'Calculations...' over 'Touch'

![F-047]()

### F-048 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-3d-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click_text 3D`
4. `wait 40`
5. `key ctrl+k`
6. `wait 4`
7. `text preferences`
8. `wait 6`
9. `key Enter`
10. `wait 40`
11. `key ctrl+k`
12. `wait 4`
13. `text standards check`
14. `wait 6`
15. `key Enter`
16. `wait 40`
17. `shot windows-open`
18. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'IEC 60204-1' over 'Auto'; 'IEC 60204-1' over 'Always'; 'NFPA 79' over 'Icons only'

![F-048]()

### F-049 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-3d-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click_text 3D`
4. `wait 40`
5. `key ctrl+k`
6. `wait 4`
7. `text preferences`
8. `wait 6`
9. `key Enter`
10. `wait 40`
11. `key ctrl+k`
12. `wait 4`
13. `text standards check`
14. `wait 6`
15. `key Enter`
16. `wait 40`
17. `shot windows-open`
18. `check_layout`
19. `key ctrl+k`
20. `wait 4`
21. `text cooling what-if`
22. `wait 6`
23. `key Enter`
24. `wait 40`
25. `click 603 458`
26. `wait 30`
27. `shot cooling-docked`
28. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Auto'; 'Help' over 'Auto'; 'IEC 60204-1' over 'Standard'; 'Save report as PDF' over 'Shown'; 'Save report as PDF' over 'Hidden'

![F-049]()

### F-050 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-3d-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click_text 3D`
4. `wait 40`
5. `key ctrl+k`
6. `wait 4`
7. `text preferences`
8. `wait 6`
9. `key Enter`
10. `wait 40`
11. `key ctrl+k`
12. `wait 4`
13. `text standards check`
14. `wait 6`
15. `key Enter`
16. `wait 40`
17. `shot windows-open`
18. `check_layout`
19. `key ctrl+k`
20. `wait 4`
21. `text cooling what-if`
22. `wait 6`
23. `key Enter`
24. `wait 40`
25. `click 603 458`
26. `wait 30`
27. `shot cooling-docked`
28. `check_layout`
29. `click 1615 72`
30. `wait 30`
31. `shot first-folded`
32. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Auto'; 'Help' over 'Auto'; 'IEC 60204-1' over 'Standard'; 'Save report as PDF' over 'Shown'; 'Save report as PDF' over 'Hidden'

![F-050]()

### F-051 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-3d-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click_text 3D`
4. `wait 40`
5. `key ctrl+k`
6. `wait 4`
7. `text preferences`
8. `wait 6`
9. `key Enter`
10. `wait 40`
11. `key ctrl+k`
12. `wait 4`
13. `text standards check`
14. `wait 6`
15. `key Enter`
16. `wait 40`
17. `shot windows-open`
18. `check_layout`
19. `key ctrl+k`
20. `wait 4`
21. `text cooling what-if`
22. `wait 6`
23. `key Enter`
24. `wait 40`
25. `click 603 458`
26. `wait 30`
27. `shot cooling-docked`
28. `check_layout`
29. `click 1615 72`
30. `wait 30`
31. `shot first-folded`
32. `check_layout`
33. `click 1615 101`
34. `wait 30`
35. `shot two-folded`
36. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Auto'; 'Help' over 'Auto'; 'IEC 60204-1' over 'Standard'; 'Save report as PDF' over 'Shown'; 'Save report as PDF' over 'Hidden'

![F-051]()

### F-052 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-3d-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click_text 3D`
4. `wait 40`
5. `key ctrl+k`
6. `wait 4`
7. `text preferences`
8. `wait 6`
9. `key Enter`
10. `wait 40`
11. `key ctrl+k`
12. `wait 4`
13. `text standards check`
14. `wait 6`
15. `key Enter`
16. `wait 40`
17. `shot windows-open`
18. `check_layout`
19. `key ctrl+k`
20. `wait 4`
21. `text cooling what-if`
22. `wait 6`
23. `key Enter`
24. `wait 40`
25. `click 603 458`
26. `wait 30`
27. `shot cooling-docked`
28. `check_layout`
29. `click 1615 72`
30. `wait 30`
31. `shot first-folded`
32. `check_layout`
33. `click 1615 101`
34. `wait 30`
35. `shot two-folded`
36. `check_layout`
37. `click 1615 72`
38. `wait 30`
39. `shot first-unfolded`
40. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Auto'; 'Help' over 'Auto'; 'IEC 60204-1' over 'Standard'; 'Save report as PDF' over 'Shown'; 'Save report as PDF' over 'Hidden'

![F-052]()

### F-053 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-cabinet-1366` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click_text Cabinet`
4. `wait 30`
5. `key ctrl+k`
6. `wait 4`
7. `text preferences`
8. `wait 6`
9. `key Enter`
10. `wait 40`
11. `key ctrl+k`
12. `wait 4`
13. `text standards check`
14. `wait 6`
15. `key Enter`
16. `wait 40`
17. `shot windows-open`
18. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Standard'; 'Help' over 'Standard'; 'Save report as PDF' over 'Auto'; 'Save report as PDF' over 'Always'; 'Save as web page' over 'Icons only'

![F-053]()

### F-054 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-cabinet-1366` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click_text Cabinet`
4. `wait 30`
5. `key ctrl+k`
6. `wait 4`
7. `text preferences`
8. `wait 6`
9. `key Enter`
10. `wait 40`
11. `key ctrl+k`
12. `wait 4`
13. `text standards check`
14. `wait 6`
15. `key Enter`
16. `wait 40`
17. `shot windows-open`
18. `check_layout`
19. `click 1061 72`
20. `wait 30`
21. `shot first-folded`
22. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Standard'; 'Help' over 'Standard'; 'Save report as PDF' over 'Auto'; 'Save report as PDF' over 'Always'; 'Save as web page' over 'Icons only'

![F-054]()

### F-055 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-cabinet-1366` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click_text Cabinet`
4. `wait 30`
5. `key ctrl+k`
6. `wait 4`
7. `text preferences`
8. `wait 6`
9. `key Enter`
10. `wait 40`
11. `key ctrl+k`
12. `wait 4`
13. `text standards check`
14. `wait 6`
15. `key Enter`
16. `wait 40`
17. `shot windows-open`
18. `check_layout`
19. `click 1061 72`
20. `wait 30`
21. `shot first-folded`
22. `check_layout`
23. `click 1061 101`
24. `wait 30`
25. `shot two-folded`
26. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Standard'; 'Help' over 'Standard'; 'Save report as PDF' over 'Auto'; 'Save report as PDF' over 'Always'; 'Save as web page' over 'Icons only'

![F-055]()

### F-056 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-cabinet-1366` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click_text Cabinet`
4. `wait 30`
5. `key ctrl+k`
6. `wait 4`
7. `text preferences`
8. `wait 6`
9. `key Enter`
10. `wait 40`
11. `key ctrl+k`
12. `wait 4`
13. `text standards check`
14. `wait 6`
15. `key Enter`
16. `wait 40`
17. `shot windows-open`
18. `check_layout`
19. `click 1061 72`
20. `wait 30`
21. `shot first-folded`
22. `check_layout`
23. `click 1061 101`
24. `wait 30`
25. `shot two-folded`
26. `check_layout`
27. `click 1061 72`
28. `wait 30`
29. `shot first-unfolded`
30. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Standard'; 'Help' over 'Standard'; 'Save report as PDF' over 'Auto'; 'Save report as PDF' over 'Always'; 'Save as web page' over 'Icons only'

![F-056]()

### F-057 S4 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-cabinet-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click_text Cabinet`
4. `wait 30`
5. `key ctrl+k`
6. `wait 4`
7. `text preferences`
8. `wait 6`
9. `key Enter`
10. `wait 40`
11. `key ctrl+k`
12. `wait 4`
13. `text standards check`
14. `wait 6`
15. `key Enter`
16. `wait 40`
17. `shot windows-open`
18. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '▶ Heat not run' over 'Hidden'; 'NFPA 79' over 'Help'; 'Help' over '1 min'; 'Calculations...' over 'Help'

![F-057]()

### F-058 S4 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-cabinet-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click_text Cabinet`
4. `wait 30`
5. `key ctrl+k`
6. `wait 4`
7. `text preferences`
8. `wait 6`
9. `key Enter`
10. `wait 40`
11. `key ctrl+k`
12. `wait 4`
13. `text standards check`
14. `wait 6`
15. `key Enter`
16. `wait 40`
17. `shot windows-open`
18. `check_layout`
19. `click 1615 72`
20. `wait 30`
21. `shot first-folded`
22. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '▶ Heat not run' over 'Hidden'; 'NFPA 79' over 'Help'; 'Help' over '1 min'; 'Calculations...' over 'Help'

![F-058]()

### F-059 S4 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-cabinet-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click_text Cabinet`
4. `wait 30`
5. `key ctrl+k`
6. `wait 4`
7. `text preferences`
8. `wait 6`
9. `key Enter`
10. `wait 40`
11. `key ctrl+k`
12. `wait 4`
13. `text standards check`
14. `wait 6`
15. `key Enter`
16. `wait 40`
17. `shot windows-open`
18. `check_layout`
19. `click 1615 72`
20. `wait 30`
21. `shot first-folded`
22. `check_layout`
23. `click 1615 101`
24. `wait 30`
25. `shot two-folded`
26. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '▶ Heat not run' over 'Hidden'; 'NFPA 79' over 'Help'; 'Help' over '1 min'; 'Calculations...' over 'Help'

![F-059]()

### F-060 S4 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-cabinet-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click_text Cabinet`
4. `wait 30`
5. `key ctrl+k`
6. `wait 4`
7. `text preferences`
8. `wait 6`
9. `key Enter`
10. `wait 40`
11. `key ctrl+k`
12. `wait 4`
13. `text standards check`
14. `wait 6`
15. `key Enter`
16. `wait 40`
17. `shot windows-open`
18. `check_layout`
19. `click 1615 72`
20. `wait 30`
21. `shot first-folded`
22. `check_layout`
23. `click 1615 101`
24. `wait 30`
25. `shot two-folded`
26. `check_layout`
27. `click 1615 72`
28. `wait 30`
29. `shot first-unfolded`
30. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '▶ Heat not run' over 'Hidden'; 'NFPA 79' over 'Help'; 'Help' over '1 min'; 'Calculations...' over 'Help'

![F-060]()

### F-061 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-schematic-1366` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `key ctrl+k`
4. `wait 4`
5. `text preferences`
6. `wait 6`
7. `key Enter`
8. `wait 40`
9. `key ctrl+k`
10. `wait 4`
11. `text standards check`
12. `wait 6`
13. `key Enter`
14. `wait 40`
15. `shot windows-open`
16. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Standard'; 'Help' over 'Standard'; 'Save report as PDF' over 'Auto'; 'Save report as PDF' over 'Always'; 'Save as web page' over 'Icons only'

![F-061]()

### F-062 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-schematic-1366` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `key ctrl+k`
4. `wait 4`
5. `text preferences`
6. `wait 6`
7. `key Enter`
8. `wait 40`
9. `key ctrl+k`
10. `wait 4`
11. `text standards check`
12. `wait 6`
13. `key Enter`
14. `wait 40`
15. `shot windows-open`
16. `check_layout`
17. `click 1061 72`
18. `wait 30`
19. `shot first-folded`
20. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Standard'; 'Help' over 'Standard'; 'Save report as PDF' over 'Auto'; 'Save report as PDF' over 'Always'; 'Save as web page' over 'Icons only'

![F-062]()

### F-063 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-schematic-1366` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `key ctrl+k`
4. `wait 4`
5. `text preferences`
6. `wait 6`
7. `key Enter`
8. `wait 40`
9. `key ctrl+k`
10. `wait 4`
11. `text standards check`
12. `wait 6`
13. `key Enter`
14. `wait 40`
15. `shot windows-open`
16. `check_layout`
17. `click 1061 72`
18. `wait 30`
19. `shot first-folded`
20. `check_layout`
21. `click 1061 101`
22. `wait 30`
23. `shot two-folded`
24. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Standard'; 'Help' over 'Standard'; 'Save report as PDF' over 'Auto'; 'Save report as PDF' over 'Always'; 'Save as web page' over 'Icons only'

![F-063]()

### F-064 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-schematic-1366` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `key ctrl+k`
4. `wait 4`
5. `text preferences`
6. `wait 6`
7. `key Enter`
8. `wait 40`
9. `key ctrl+k`
10. `wait 4`
11. `text standards check`
12. `wait 6`
13. `key Enter`
14. `wait 40`
15. `shot windows-open`
16. `check_layout`
17. `click 1061 72`
18. `wait 30`
19. `shot first-folded`
20. `check_layout`
21. `click 1061 101`
22. `wait 30`
23. `shot two-folded`
24. `check_layout`
25. `click 1061 72`
26. `wait 30`
27. `shot first-unfolded`
28. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Standard'; 'Help' over 'Standard'; 'Save report as PDF' over 'Auto'; 'Save report as PDF' over 'Always'; 'Save as web page' over 'Icons only'

![F-064]()

### F-065 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-schematic-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `key ctrl+k`
4. `wait 4`
5. `text preferences`
6. `wait 6`
7. `key Enter`
8. `wait 40`
9. `key ctrl+k`
10. `wait 4`
11. `text standards check`
12. `wait 6`
13. `key Enter`
14. `wait 40`
15. `shot windows-open`
16. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'NFPA 79' over 'Help'; 'Help' over '1 min'; 'Calculations...' over 'Help'

![F-065]()

### F-066 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-schematic-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `key ctrl+k`
4. `wait 4`
5. `text preferences`
6. `wait 6`
7. `key Enter`
8. `wait 40`
9. `key ctrl+k`
10. `wait 4`
11. `text standards check`
12. `wait 6`
13. `key Enter`
14. `wait 40`
15. `shot windows-open`
16. `check_layout`
17. `click 1615 72`
18. `wait 30`
19. `shot first-folded`
20. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'NFPA 79' over 'Help'; 'Help' over '1 min'; 'Calculations...' over 'Help'

![F-066]()

### F-067 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-schematic-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `key ctrl+k`
4. `wait 4`
5. `text preferences`
6. `wait 6`
7. `key Enter`
8. `wait 40`
9. `key ctrl+k`
10. `wait 4`
11. `text standards check`
12. `wait 6`
13. `key Enter`
14. `wait 40`
15. `shot windows-open`
16. `check_layout`
17. `click 1615 72`
18. `wait 30`
19. `shot first-folded`
20. `check_layout`
21. `click 1615 101`
22. `wait 30`
23. `shot two-folded`
24. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'NFPA 79' over 'Help'; 'Help' over '1 min'; 'Calculations...' over 'Help'

![F-067]()

### F-068 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7440-dock-stack-top-schematic-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `key ctrl+k`
4. `wait 4`
5. `text preferences`
6. `wait 6`
7. `key Enter`
8. `wait 40`
9. `key ctrl+k`
10. `wait 4`
11. `text standards check`
12. `wait 6`
13. `key Enter`
14. `wait 40`
15. `shot windows-open`
16. `check_layout`
17. `click 1615 72`
18. `wait 30`
19. `shot first-folded`
20. `check_layout`
21. `click 1615 101`
22. `wait 30`
23. `shot two-folded`
24. `check_layout`
25. `click 1615 72`
26. `wait 30`
27. `shot first-unfolded`
28. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'NFPA 79' over 'Help'; 'Help' over '1 min'; 'Calculations...' over 'Help'

![F-068]()

### F-069 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `77-3d-heat-vents-hover` at 1366x768. Kind: layout-maybe.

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
11. `wait 30`
12. `try click_text Cancel`
13. `wait 30`
14. `try click_text Cancel`
15. `wait 20`
16. `click_text "Add opening"`
17. `wait 10`
18. `click_text "Filter fan, low on the door"`
19. `wait 10`
20. `click_text "Add opening"`
21. `wait 10`
22. `click_text "Grille, high on the right wall"`
23. `wait 20`
24. `click_text "2  Grille, in the right wall"`
25. `wait 10`
26. `move 700 650`
27. `wait 10`
28. `shot none-marked`
29. `move 125 434`
30. `wait 10`
31. `shot row-hovered`
32. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-069]()

### F-070 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `86-device-off-rail-centre` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/door-cutouts.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `shot old-plan`
6. `expect_not "Second use of widget ID"`
7. `click_text "Warning: " Button`
8. `wait 10`
9. `expect "off the middle of its DIN rail"`
10. `expect "Centre rails on devices"`
11. `shot problems-named`
12. `check_layout`
13. `key Escape`
14. `wait 3`
15. `click 627 190`
16. `wait 10`
17. `scroll 1190 500 -900`
18. `wait 5`
19. `expect "off the middle of its DIN rail"`
20. `shot inspector-line`
21. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Warning: Device off its rail's middle' over 'Error: Duct overlaps something and 1 mor...'; 'Warning: Device off its rail's middle' over 'Error: Duct overlaps something and 1 mor...'; 'Error: Duct overlaps something and 1 mor...' over 'Warning: Device off its rail's middle'; 'Warning: Device off its rail's middle' over 'Error: Duct overlaps something and 1 mor...'; 'Error: Duct overlaps something and 1 mor...' over 'Warning: Device off its rail's middle'

![F-070]()

### F-071 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `87-centre-rails-on-devices-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/door-cutouts.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `shot before`
6. `key ctrl+k`
7. `wait 3`
8. `text rails and ducts`
9. `wait 4`
10. `key Enter`
11. `wait 10`
12. `click 1875 72`
13. `wait 20`
14. `expect "Centre rails on devices"`
15. `shot window`
16. `click_text "Centre rails on devices"`
17. `wait 10`
18. `expect "devices unmoved"`
19. `shot after`
20. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Reports' over 'Close window'; ' New' over 'Lesson: Rails and wiring ducts'; 'File them' over 'Rail 94'; '+CAB' over 'Add duct'; '  Rules' over 'Centre rails on devices'

![F-071]()

### F-072 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `87-centre-rails-on-devices` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/door-cutouts.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `shot before`
6. `key ctrl+k`
7. `wait 3`
8. `text rails and ducts`
9. `wait 4`
10. `key Enter`
11. `wait 10`
12. `click 1321 72`
13. `wait 20`
14. `expect "Centre rails on devices"`
15. `shot window`
16. `click_text "Centre rails on devices"`
17. `wait 10`
18. `expect "devices unmoved"`
19. `shot after`
20. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cabinet' over 'Close window'; '+CAB' over 'Lesson: Rails and wiring ducts'; '  Rules' over 'Add duct'; '  Plate setup' over 'Add vertical duct'; '  Size enclosure' over 'Centre rails on devices'

![F-072]()

### F-073 S3 `devices unmoved` not on screen

Scenario `87-centre-rails-on-devices` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/door-cutouts.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `shot before`
6. `key ctrl+k`
7. `wait 3`
8. `text rails and ducts`
9. `wait 4`
10. `key Enter`
11. `wait 10`
12. `click 1321 72`
13. `wait 20`
14. `expect "Centre rails on devices"`
15. `shot window`
16. `click_text "Centre rails on devices"`
17. `wait 10`
18. `expect "devices unmoved"`
19. `shot after`
20. `check_layout`
21. `key ctrl+z`
22. `wait 10`
23. `shot undone`
24. `click_text "Centre rails on devices"`
25. `wait 10`
26. `expect "devices unmoved"`

- Expected: a control or text containing `devices unmoved`
- Saw: not found in the widget tree

![F-073]()

### F-074 S3 `No room for a copy` not on screen

Scenario `9431-3d-flag-on-device-1920x1080` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-3d-no-room.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 40`
5. `shot triangle-on-device`
6. `check_layout`
7. `click 750 330`
8. `wait 8`
9. `key ctrl+k`
10. `text duplicate the selected devices in 3d`
11. `wait 5`
12. `key Enter`
13. `wait 10`
14. `move 300 600`
15. `wait 6`
16. `expect "No room for a copy"`

- Expected: a control or text containing `No room for a copy`
- Saw: not found in the widget tree

![F-074]()

### F-075 S3 `Locate` not on screen

Scenario `9431-3d-flag-on-device-1920x1080` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-3d-no-room.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 40`
5. `shot triangle-on-device`
6. `check_layout`
7. `click 750 330`
8. `wait 8`
9. `key ctrl+k`
10. `text duplicate the selected devices in 3d`
11. `wait 5`
12. `key Enter`
13. `wait 10`
14. `move 300 600`
15. `wait 6`
16. `expect "No room for a copy"`
17. `shot refusal-amber-triangle-pointer-elsewhere`
18. `check_layout`
19. `click 300 600`
20. `wait 8`
21. `expect_not "No room for a copy"`
22. `shot refusal-gone`
23. `click 1100 564`
24. `wait 8`
25. `expect "Locate"`

- Expected: a control or text containing `Locate`
- Saw: not found in the widget tree

![F-075]()

### F-076 S3 `Waive` not on screen

Scenario `9431-3d-flag-on-device-1920x1080` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-3d-no-room.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 40`
5. `shot triangle-on-device`
6. `check_layout`
7. `click 750 330`
8. `wait 8`
9. `key ctrl+k`
10. `text duplicate the selected devices in 3d`
11. `wait 5`
12. `key Enter`
13. `wait 10`
14. `move 300 600`
15. `wait 6`
16. `expect "No room for a copy"`
17. `shot refusal-amber-triangle-pointer-elsewhere`
18. `check_layout`
19. `click 300 600`
20. `wait 8`
21. `expect_not "No room for a copy"`
22. `shot refusal-gone`
23. `click 1100 564`
24. `wait 8`
25. `expect "Locate"`
26. `expect "Waive"`

- Expected: a control or text containing `Waive`
- Saw: not found in the widget tree

![F-076]()

### F-077 S3 step failed: click_text Locate Button

Scenario `9431-3d-flag-on-device-1920x1080` at 1920x1080. Kind: step.

Steps:

1. `open qa/fixtures/cabinet-3d-no-room.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 40`
5. `shot triangle-on-device`
6. `check_layout`
7. `click 750 330`
8. `wait 8`
9. `key ctrl+k`
10. `text duplicate the selected devices in 3d`
11. `wait 5`
12. `key Enter`
13. `wait 10`
14. `move 300 600`
15. `wait 6`
16. `expect "No room for a copy"`
17. `shot refusal-amber-triangle-pointer-elsewhere`
18. `check_layout`
19. `click 300 600`
20. `wait 8`
21. `expect_not "No room for a copy"`
22. `shot refusal-gone`
23. `click 1100 564`
24. `wait 8`
25. `expect "Locate"`
26. `expect "Waive"`
27. `shot popover`
28. `check_layout`
29. `click_text Locate Button`

- Expected: the step runs
- Saw: no enabled widget labelled `Locate` (match 1)

![F-077]()

### F-078 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9941-docked-windows-reach-their-buttons` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-lesson.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text macros`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `shot macros`
10. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Brake rectifier with DC-side switching  ...' over 'Import...'; 'Brake rectifier with DC-side switching  ...' over 'Export pack...'

![F-078]()

### F-079 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9941-docked-windows-reach-their-buttons` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-lesson.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text macros`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `shot macros`
10. `check_layout`
11. `expect_enabled "Import..."`
12. `expect_enabled "Export pack..."`
13. `open qa/fixtures/cabinet-lesson.novo`
14. `wait 20`
15. `key ctrl+k`
16. `wait 4`
17. `text wire numbering`
18. `wait 6`
19. `key Enter`
20. `wait 30`
21. `shot numbering`
22. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'p2.1' over 'Number'

![F-079]()

### F-080 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9941-docked-windows-reach-their-buttons` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-lesson.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text macros`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `shot macros`
10. `check_layout`
11. `expect_enabled "Import..."`
12. `expect_enabled "Export pack..."`
13. `open qa/fixtures/cabinet-lesson.novo`
14. `wait 20`
15. `key ctrl+k`
16. `wait 4`
17. `text wire numbering`
18. `wait 6`
19. `key Enter`
20. `wait 30`
21. `shot numbering`
22. `check_layout`
23. `click_text "Scheme and mode"`
24. `wait 10`
25. `shot numbering-settings`
26. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'p1.2' over 'Number'

![F-080]()

### F-081 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9941-docked-windows-reach-their-buttons` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-lesson.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text macros`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `shot macros`
10. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Brake rectifier with DC-side switching  ...' over 'Import...'; 'Brake rectifier with DC-side switching  ...' over 'Export pack...'

![F-081]()

### F-082 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9942-docked-windows-import-rails-3d-strip` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog crates/novo-interop/tests/fixtures/pxf/synthetic-small.epj`
4. `key ctrl+k`
5. `wait 4`
6. `text Import EPLAN project`
7. `wait 6`
8. `key Enter`
9. `wait 20`
10. `shot eplan-import`
11. `check_layout`
12. `click_text Import #1 Button`
13. `wait 20`
14. `expect_scene Q1`
15. `open qa/fixtures/cabinet-lesson.novo`
16. `wait 20`
17. `click_text Cabinet #1`
18. `wait 30`
19. `key ctrl+k`
20. `wait 3`
21. `text rails and ducts`
22. `wait 4`
23. `key Enter`
24. `wait 20`
25. `shot rails`
26. `check_layout`
27. `expect "Carries"`
28. `open qa/fixtures/cabinet-lesson.novo`
29. `wait 20`
30. `click_text 3D #1`
31. `wait 60`
32. `key ctrl+k`
33. `wait 3`
34. `text Select all devices`
35. `wait 4`
36. `key Enter`
37. `wait 20`
38. `shot align-strip`
39. `check_layout`
40. `expect_enabled "Spread down"`
41. `expect_enabled "Bottom"`
42. `open qa/fixtures/cabinet-lesson.novo`
43. `wait 20`
44. `key ctrl+k`
45. `wait 3`
46. `text calculations`
47. `wait 4`
48. `key Enter`
49. `wait 30`
50. `shot calculations`
51. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Not now' over 'Motor starters'

![F-082]()

### F-083 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9944-docked-macro-panes-reach-their-buttons` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-lesson.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text macros`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `shot macros`
10. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Brake rectifier with DC-side switching  ...' over 'Import...'; 'Brake rectifier with DC-side switching  ...' over 'Export pack...'

![F-083]()

### F-084 S4 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9944-docked-macro-panes-reach-their-buttons` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-lesson.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text macros`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `shot macros`
10. `check_layout`
11. `expect_enabled "Import..."`
12. `open qa/fixtures/cabinet-lesson.novo`
13. `wait 20`
14. `key ctrl+k`
15. `wait 4`
16. `text place list`
17. `wait 8`
18. `key Enter`
19. `wait 10`
20. `text "F1 mcb 3p x2"`
21. `key Enter`
22. `text "K1 contactor"`
23. `key Enter`
24. `text "Q1 mccb"`
25. `key Enter`
26. `text "M1 motor"`
27. `key Enter`
28. `text "S1 button"`
29. `key Enter`
30. `text "H1 lamp"`
31. `key Enter`
32. `text "T1 transformer"`
33. `key Enter`
34. `text "X1 terminal x3"`
35. `key Enter`
36. `text "F2 fuse"`
37. `key Enter`
38. `text "K2 relay"`
39. `key Enter`
40. `text "Q2 switch"`
41. `key Enter`
42. `text "M2 motor"`
43. `key Enter`
44. `text "S2 button"`
45. `key Enter`
46. `text "H2 lamp"`
47. `key Enter`
48. `text "F3 mcb"`
49. `key Enter`
50. `text "K3 contactor"`
51. `key Enter`
52. `wait 12`
53. `shot place-list`
54. `check_layout`
55. `expect_enabled "Place "`
56. `open qa/fixtures/cabinet-lesson.novo`
57. `wait 20`
58. `key ctrl+k`
59. `wait 4`
60. `text edit macro parameters`
61. `wait 8`
62. `key Enter`
63. `wait 20`
64. `shot edit-parameters`
65. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Motor feeder reversing  (46)' over ''; 'Motor feeder reversing  (46)' over 'Help'; 'Hoist load limit with latching relay  (5...' over 'Add parameter'; 'Export pack...' over 'Control supply 48 V AC and 24 V DC'

![F-084]()

### F-085 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9944-docked-macro-panes-reach-their-buttons` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-lesson.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text macros`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `shot macros`
10. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Brake rectifier with DC-side switching  ...' over 'Import...'; 'Brake rectifier with DC-side switching  ...' over 'Export pack...'

![F-085]()

### F-086 S4 10 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9944-docked-macro-panes-reach-their-buttons` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-lesson.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 4`
5. `text macros`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `shot macros`
10. `check_layout`
11. `expect_enabled "Import..."`
12. `open qa/fixtures/cabinet-lesson.novo`
13. `wait 20`
14. `key ctrl+k`
15. `wait 4`
16. `text place list`
17. `wait 8`
18. `key Enter`
19. `wait 10`
20. `text "F1 mcb 3p x2"`
21. `key Enter`
22. `text "K1 contactor"`
23. `key Enter`
24. `text "Q1 mccb"`
25. `key Enter`
26. `text "M1 motor"`
27. `key Enter`
28. `text "S1 button"`
29. `key Enter`
30. `text "H1 lamp"`
31. `key Enter`
32. `text "T1 transformer"`
33. `key Enter`
34. `text "X1 terminal x3"`
35. `key Enter`
36. `text "F2 fuse"`
37. `key Enter`
38. `text "K2 relay"`
39. `key Enter`
40. `text "Q2 switch"`
41. `key Enter`
42. `text "M2 motor"`
43. `key Enter`
44. `text "S2 button"`
45. `key Enter`
46. `text "H2 lamp"`
47. `key Enter`
48. `text "F3 mcb"`
49. `key Enter`
50. `text "K3 contactor"`
51. `key Enter`
52. `wait 12`
53. `shot place-list`
54. `check_layout`
55. `expect_enabled "Place "`
56. `open qa/fixtures/cabinet-lesson.novo`
57. `wait 20`
58. `key ctrl+k`
59. `wait 4`
60. `text edit macro parameters`
61. `wait 8`
62. `key Enter`
63. `wait 20`
64. `shot edit-parameters`
65. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Brake rectifier with DC-side switching  ...' over 'Import...'; 'Brake rectifier with DC-side switching  ...' over 'Export pack...'; 'Hoist drive with encoder speed feedback ...' over ''; 'Hoist drive with encoder speed feedback ...' over 'Help'; 'Hoist drive with encoder speed feedback ...' over ''

![F-086]()

### F-087 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9945-cables-drawer-part-row-assigns` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-lesson.novo`
2. `wait 20`
3. `click_text Cables`
4. `wait 12`
5. `shot drawer`
6. `click_text "Change..."`
7. `wait 10`
8. `shot picker`
9. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Generic cable GEN-CAB-FE180-5G1_5-E30' over '12'; 'Generic cable GEN-CAB-FE180-5G1_5-E30' over 'From layout'

![F-087]()

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
