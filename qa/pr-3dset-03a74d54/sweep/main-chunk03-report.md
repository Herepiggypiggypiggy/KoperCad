# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 86 run(s): 74 passed, 12 failed; 53 finding(s) (17 blocking, S1 to S3).

Program: `/home/user/target-main/debug/kopercad`, built 1796100652 (unix time), source at git 65dda09471.

App: 1920.0x1080.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Help icons: a long ? popup scrolls inside the window at 1920x1080 (7434-help-popup-scroll-1920x1080) | 3D | 1920x1080 | fail | F-001, F-002, F-003 | 6 |
| Help icons: a short ? popup keeps its natural size, no gap and no scrollbar at 1366x768 (7435-help-popup-short-1366x768) | 3D | 1366x768 | pass | - | 1 |
| Docked windows stack from the top: windows open in the right strip, fold and unfold in place, order stays (3d, 1366x768) (7440-dock-stack-top-3d-1366) | Windows | 1366x768 | pass | F-004, F-005, F-006, F-007, F-008 | 10 |
| Docked windows stack from the top: windows open in the right strip, fold and unfold in place, order stays (3d, 1920x1080) (7440-dock-stack-top-3d-1920) | Windows | 1920x1080 | pass | F-009, F-010, F-011, F-012, F-013 | 10 |
| Docked windows stack from the top: windows open in the right strip, fold and unfold in place, order stays (cabinet, 1366x768) (7440-dock-stack-top-cabinet-1366) | Windows | 1366x768 | pass | F-014, F-015, F-016, F-017 | 8 |
| Docked windows stack from the top: windows open in the right strip, fold and unfold in place, order stays (cabinet, 1920x1080) (7440-dock-stack-top-cabinet-1920) | Windows | 1920x1080 | pass | F-018, F-019, F-020, F-021 | 8 |
| Docked windows stack from the top: windows open in the right strip, fold and unfold in place, order stays (schematic, 1366x768) (7440-dock-stack-top-schematic-1366) | Windows | 1366x768 | pass | F-022, F-023, F-024, F-025 | 8 |
| Docked windows stack from the top: windows open in the right strip, fold and unfold in place, order stays (schematic, 1920x1080) (7440-dock-stack-top-schematic-1920) | Windows | 1920x1080 | pass | F-026, F-027, F-028, F-029 | 8 |
| 3D Heat: vents and fans drawn in the cabinet, airflow coloured by speed (75-3d-heat-vents) | 3D | 1366x768 | fail | F-030, F-031, F-032, F-033, F-034 | 19 |
| 3D Heat: vents and fans drawn in the cabinet, airflow coloured by speed (75-3d-heat-vents) | 3D | 1920x1080 | fail | F-035 | 15 |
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
| 3D: the Wire runs list says how many wires are drawn and how long they are (7650-wire-runs-count-1366x768) | 3D | 1366x768 | pass | F-036 | 2 |
| 3D: the Wire runs list says how many wires are drawn and how long they are (7651-wire-runs-count-1920x1080) | 3D | 1920x1080 | pass | - | 1 |
| A typed rail Left that leaves the plate is refused (7660-rail-card-off-plate-1366x768) | 3D | 1366x768 | pass | - | 1 |
| A typed duct Left that leaves the plate is refused (7661-rail-card-off-plate-1920x1080) | 3D | 1920x1080 | pass | - | 1 |
| 3D Heat vents: the row under the pointer marks its wall in the cabinet (77-3d-heat-vents-hover) | 3D | 1366x768 | pass | F-037 | 4 |
| 3D rail: rows, expand, Align flyout, chip stays clear (771-3d-rail) | Layout | 1366x768 | pass | - | 3 |
| 3D rail: rows, expand, Align flyout, chip stays clear (771-3d-rail) | Layout | 1920x1080 | pass | - | 3 |
| Ctrl+K go to page 1a finds the page (791-go-to-page-in-palette) | Schematic | 1366x768 | pass | - | 1 |
| Ctrl+K go to page 1a finds the page (791-go-to-page-in-palette) | Schematic | 1920x1080 | pass | - | 1 |
| User manual: Help menu, F1 and the screenshots the manual uses (80-manual-help) | Help | 1366x768 | pass | - | 7 |
| User manual: Help menu, F1 and the screenshots the manual uses (80-manual-help) | Help | 1920x1080 | pass | - | 7 |
| Cabinet lesson project: parts drawn as devices on rails, in the plate and in 3D (81-cabinet-lesson-parts) | Cabinet | 1366x768 | pass | - | 4 |
| Cabinet lesson project: parts drawn as devices on rails, in the plate and in 3D (81-cabinet-lesson-parts) | Cabinet | 1920x1080 | pass | - | 4 |
| Cooling advice: sweep vent and fan places, show the best few, add one to Vents and fans (85-cooling-advice) | Heat | 1366x768 | pass | - | 7 |
| Cooling advice: sweep vent and fan places, show the best few, add one to Vents and fans (85-cooling-advice) | Heat | 1920x1080 | pass | - | 7 |
| Ctrl+K: learning paths finds Learn and continue lesson finds the lesson command (85-palette-learn-words) | Learn | 1366x768 | pass | - | 2 |
| Ctrl+K: learning paths finds Learn and continue lesson finds the lesson command (85-palette-learn-words) | Learn | 1920x1080 | pass | - | 2 |
| 3D view: device problem and refused copy are triangles (1366x768) (9430-3d-flag-on-device-1366x768) | 3D | 1366x768 | pass | - | 3 |
| 3D view: device problem and refused copy are triangles (1920x1080) (9431-3d-flag-on-device-1920x1080) | 3D | 1920x1080 | fail | F-038, F-039, F-040, F-041 | 8 |
| 3D shell and door follow the chosen enclosure (spec a, synthetic) (95101-3d-shell-spec-a) | Cabinet | 1366x768 | pass | - | 3 |
| 3D shell and door follow the chosen enclosure (spec a, synthetic) (95101b-3d-shell-spec-a-1920) | Cabinet | 1920x1080 | pass | - | 3 |
| 3D shell and door follow the chosen enclosure (spec b, synthetic) (95102-3d-shell-spec-b) | Cabinet | 1366x768 | pass | - | 3 |
| 3D shell and door follow the chosen enclosure (spec b, synthetic) (95102b-3d-shell-spec-b-1920) | Cabinet | 1920x1080 | pass | - | 3 |
| Cooling selection follows the enclosure record: catalogue size shows its source and the estimate notice (9520-cooling-follows-enclosure-record) | 3D | 1366x768 | pass | F-042 | 2 |
| Cooling selection follows the enclosure record: catalogue size shows its source and the estimate notice (9520-cooling-follows-enclosure-record) | 3D | 1920x1080 | pass | - | 1 |
| Cooling selection names the missing outside depth of the enclosure record (9521-cooling-enclosure-record-missing-depth) | 3D | 1366x768 | fail | F-043 | 1 |
| Cooling selection names the missing outside depth of the enclosure record (9521-cooling-enclosure-record-missing-depth) | 3D | 1920x1080 | fail | F-044 | 1 |
| 3D view: EMC view of the drive example (classes, keep-clear bands, hot spots, card, legend, light look) (96-3d-emc) | 3D | 1366x768 | pass | - | 4 |
| 3D view: EMC view of the drive example (classes, keep-clear bands, hot spots, card, legend, light look) (96-3d-emc) | 3D | 1920x1080 | pass | - | 4 |
| 3D Heat: a fan thinner than any common cabinet fan shows a warning (98-thin-fan-warning) | 3D | 1366x768 | fail | F-045, F-046, F-047 | 10 |
| 3D Heat: a fan thinner than any common cabinet fan shows a warning (98-thin-fan-warning) | 3D | 1920x1080 | fail | F-048 | 8 |
| Ctrl+K: a greyed command says why when Enter is pressed (9860-command-search-greyed-says-why) | Search | 1366x768 | fail | F-049 | 3 |
| Ctrl+K: a greyed command says why when Enter is pressed (9860-command-search-greyed-says-why) | Search | 1920x1080 | fail | F-050 | 3 |
| Ctrl+K finds the grid, cabinet words and a typed circuit with values (9861-command-search-catalog-words) | Search | 1366x768 | pass | - | 3 |
| Ctrl+K finds the grid, cabinet words and a typed circuit with values (9861-command-search-catalog-words) | Search | 1920x1080 | pass | - | 3 |
| Ctrl+K lists the commands just run first (9870-ctrl-k-recents-lead) | Search | 1366x768 | pass | - | 1 |
| Ctrl+K lists the commands just run first (9870-ctrl-k-recents-lead) | Search | 1920x1080 | pass | - | 1 |
| Export opens with no project and greys what needs one (9871-export-centre-without-project) | Search | 1366x768 | fail | F-051 | 2 |
| Export opens with no project and greys what needs one (9871-export-centre-without-project) | Search | 1920x1080 | fail | F-052 | 2 |
| dol 4kW x3 places three feeders and one undo takes them back (9872-typed-circuit-copies-one-undo) | Search | 1366x768 | pass | - | 2 |
| dol 4kW x3 places three feeders and one undo takes them back (9872-typed-circuit-copies-one-undo) | Search | 1920x1080 | pass | - | 2 |
| Ctrl+K: with a project open, save as finds Save as first (9873-save-as-ranks-first-with-project) | Search | 1366x768 | pass | - | 1 |
| Ctrl+K: with a project open, save as finds Save as first (9873-save-as-ranks-first-with-project) | Search | 1920x1080 | pass | - | 1 |
| Export with no project: the explanations are behind the question mark (9880-export-no-project-help-behind-question-mark) | Search | 1366x768 | pass | - | 1 |
| Export with no project: the explanations are behind the question mark (9880-export-no-project-help-behind-question-mark) | Search | 1920x1080 | pass | - | 1 |
| Ctrl+K: a command just run is a tile at the top of the empty field (9881-ctrl-k-recent-command-tile) | Search | 1366x768 | pass | - | 1 |
| Ctrl+K: a command just run is a tile at the top of the empty field (9881-ctrl-k-recent-command-tile) | Search | 1920x1080 | pass | - | 1 |
| Q: the part placed last leads the empty field (9882-q-recent-part-leads) | Search | 1366x768 | pass | - | 1 |
| No project open: the status bar shows no grid or zoom (9883-no-project-status-bar-has-no-grid) | Search | 1366x768 | pass | - | 1 |
| No project open: the status bar shows no grid or zoom (9883-no-project-status-bar-has-no-grid) | Search | 1920x1080 | pass | - | 1 |
| Docked windows: EPLAN import, rails and ducts, terminal rename, 3D align strip and calculations stay on screen (9942-docked-windows-import-rails-3d-strip) | Windows | 1366x768 | pass | - | 4 |
| Docked windows: EPLAN import, rails and ducts, terminal rename, 3D align strip and calculations stay on screen (9942-docked-windows-import-rails-3d-strip) | Windows | 1920x1080 | pass | F-053 | 5 |
| Wire it: the strip shows all its lines at 1366x768 and 1920x1080 (9943-wire-it-strip-shows-its-last-line) | 3D | 1366x768 | pass | - | 1 |
| Wire it: the strip shows all its lines at 1366x768 and 1920x1080 (9943-wire-it-strip-shows-its-last-line) | 3D | 1920x1080 | pass | - | 1 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | 3D | 1920x1080 | `Simulate solves the air flow` not on screen | shots/7434-help-popup-scroll-1920x1080-1920x1080-01-finding-1.png |
| F-002 | S3 | 3D | 1920x1080 | `Enclosure temperatures are not yet validated` not on screen | shots/7434-help-popup-scroll-1920x1080-1920x1080-03-finding-2.png |
| F-003 | S3 | 3D | 1920x1080 | `Started from the 2D estimate` not on screen | shots/7434-help-popup-scroll-1920x1080-1920x1080-05-finding-3.png |
| F-004 | S4 | Windows | 1366x768 | 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-3d-1366-1366x768-02-finding-4.png |
| F-005 | S4 | Windows | 1366x768 | 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-3d-1366-1366x768-04-finding-5.png |
| F-006 | S4 | Windows | 1366x768 | 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-3d-1366-1366x768-06-finding-6.png |
| F-007 | S4 | Windows | 1366x768 | 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-3d-1366-1366x768-08-finding-7.png |
| F-008 | S4 | Windows | 1366x768 | 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-3d-1366-1366x768-10-finding-8.png |
| F-009 | S4 | Windows | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-3d-1920-1920x1080-02-finding-9.png |
| F-010 | S4 | Windows | 1920x1080 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-3d-1920-1920x1080-04-finding-10.png |
| F-011 | S4 | Windows | 1920x1080 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-3d-1920-1920x1080-06-finding-11.png |
| F-012 | S4 | Windows | 1920x1080 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-3d-1920-1920x1080-08-finding-12.png |
| F-013 | S4 | Windows | 1920x1080 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-3d-1920-1920x1080-10-finding-13.png |
| F-014 | S4 | Windows | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-cabinet-1366-1366x768-02-finding-14.png |
| F-015 | S4 | Windows | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-cabinet-1366-1366x768-04-finding-15.png |
| F-016 | S4 | Windows | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-cabinet-1366-1366x768-06-finding-16.png |
| F-017 | S4 | Windows | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-cabinet-1366-1366x768-08-finding-17.png |
| F-018 | S4 | Windows | 1920x1080 | 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-cabinet-1920-1920x1080-02-finding-18.png |
| F-019 | S4 | Windows | 1920x1080 | 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-cabinet-1920-1920x1080-04-finding-19.png |
| F-020 | S4 | Windows | 1920x1080 | 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-cabinet-1920-1920x1080-06-finding-20.png |
| F-021 | S4 | Windows | 1920x1080 | 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-cabinet-1920-1920x1080-08-finding-21.png |
| F-022 | S4 | Windows | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-schematic-1366-1366x768-02-finding-22.png |
| F-023 | S4 | Windows | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-schematic-1366-1366x768-04-finding-23.png |
| F-024 | S4 | Windows | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-schematic-1366-1366x768-06-finding-24.png |
| F-025 | S4 | Windows | 1366x768 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-schematic-1366-1366x768-08-finding-25.png |
| F-026 | S4 | Windows | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-schematic-1920-1920x1080-02-finding-26.png |
| F-027 | S4 | Windows | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-schematic-1920-1920x1080-04-finding-27.png |
| F-028 | S4 | Windows | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-schematic-1920-1920x1080-06-finding-28.png |
| F-029 | S4 | Windows | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7440-dock-stack-top-schematic-1920-1920x1080-08-finding-29.png |
| F-030 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/75-3d-heat-vents-1366x768-04-finding-30.png |
| F-031 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/75-3d-heat-vents-1366x768-10-finding-31.png |
| F-032 | S3 | 3D | 1366x768 | `from before your last change` not on screen | shots/75-3d-heat-vents-1366x768-15-finding-32.png |
| F-033 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/75-3d-heat-vents-1366x768-17-finding-33.png |
| F-034 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/75-3d-heat-vents-1366x768-19-finding-34.png |
| F-035 | S3 | 3D | 1920x1080 | `from before your last change` not on screen | shots/75-3d-heat-vents-1920x1080-13-finding-35.png |
| F-036 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7650-wire-runs-count-1366x768-1366x768-02-finding-36.png |
| F-037 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/77-3d-heat-vents-hover-1366x768-03-finding-37.png |
| F-038 | S3 | 3D | 1920x1080 | `No room for a copy` not on screen | shots/9431-3d-flag-on-device-1920x1080-1920x1080-02-finding-38.png |
| F-039 | S3 | 3D | 1920x1080 | `Locate` not on screen | shots/9431-3d-flag-on-device-1920x1080-1920x1080-05-finding-39.png |
| F-040 | S3 | 3D | 1920x1080 | `Waive` not on screen | shots/9431-3d-flag-on-device-1920x1080-1920x1080-06-finding-40.png |
| F-041 | S3 | 3D | 1920x1080 | step failed: click_text Locate Button | shots/9431-3d-flag-on-device-1920x1080-1920x1080-08-finding-41.png |
| F-042 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9520-cooling-follows-enclosure-record-1366x768-02-finding-42.png |
| F-043 | S3 | 3D | 1366x768 | step failed: click_text Cancel | shots/9521-cooling-enclosure-record-missing-depth-1366x768-01-finding-43.png |
| F-044 | S3 | 3D | 1920x1080 | step failed: click_text Cancel | shots/9521-cooling-enclosure-record-missing-depth-1920x1080-01-finding-44.png |
| F-045 | S3 | 3D | 1366x768 | `about 38 mm` not on screen | shots/98-thin-fan-warning-1366x768-03-finding-45.png |
| F-046 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/98-thin-fan-warning-1366x768-05-finding-46.png |
| F-047 | S4 | 3D | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/98-thin-fan-warning-1366x768-10-finding-47.png |
| F-048 | S3 | 3D | 1920x1080 | `about 38 mm` not on screen | shots/98-thin-fan-warning-1920x1080-03-finding-48.png |
| F-049 | S3 | Search | 1366x768 | `No project is open` not on screen | shots/9860-command-search-greyed-says-why-1366x768-02-finding-49.png |
| F-050 | S3 | Search | 1920x1080 | `No project is open` not on screen | shots/9860-command-search-greyed-says-why-1920x1080-02-finding-50.png |
| F-051 | S3 | Search | 1366x768 | `No project is open` not on screen | shots/9871-export-centre-without-project-1366x768-01-finding-51.png |
| F-052 | S3 | Search | 1920x1080 | `No project is open` not on screen | shots/9871-export-centre-without-project-1920x1080-01-finding-52.png |
| F-053 | S4 | Windows | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9942-docked-windows-import-rails-3d-strip-1920x1080-05-finding-53.png |

### F-001 S3 `Simulate solves the air flow` not on screen

Scenario `7434-help-popup-scroll-1920x1080` at 1920x1080. Kind: expect.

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
22. `click 1849 311`
23. `wait 10`
24. `expect "Simulate solves the air flow"`

- Expected: a control or text containing `Simulate solves the air flow`
- Saw: not found in the widget tree

![F-001](shots/7434-help-popup-scroll-1920x1080-1920x1080-01-finding-1.png)

### F-002 S3 `Enclosure temperatures are not yet validated` not on screen

Scenario `7434-help-popup-scroll-1920x1080` at 1920x1080. Kind: expect.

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
22. `click 1849 311`
23. `wait 10`
24. `expect "Simulate solves the air flow"`
25. `shot popup-top`
26. `scroll 1750 520 -300`
27. `wait 6`
28. `expect "Enclosure temperatures are not yet validated"`

- Expected: a control or text containing `Enclosure temperatures are not yet validated`
- Saw: not found in the widget tree

![F-002](shots/7434-help-popup-scroll-1920x1080-1920x1080-03-finding-2.png)

### F-003 S3 `Started from the 2D estimate` not on screen

Scenario `7434-help-popup-scroll-1920x1080` at 1920x1080. Kind: expect.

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
22. `click 1849 311`
23. `wait 10`
24. `expect "Simulate solves the air flow"`
25. `shot popup-top`
26. `scroll 1750 520 -300`
27. `wait 6`
28. `expect "Enclosure temperatures are not yet validated"`
29. `shot popup-scrolled`
30. `scroll 1750 520 -3000`
31. `wait 6`
32. `expect "Started from the 2D estimate"`

- Expected: a control or text containing `Started from the 2D estimate`
- Saw: not found in the widget tree

![F-003](shots/7434-help-popup-scroll-1920x1080-1920x1080-05-finding-3.png)

### F-004 S4 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-004](shots/7440-dock-stack-top-3d-1366-1366x768-02-finding-4.png)

### F-005 S4 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-005](shots/7440-dock-stack-top-3d-1366-1366x768-04-finding-5.png)

### F-006 S4 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-006](shots/7440-dock-stack-top-3d-1366-1366x768-06-finding-6.png)

### F-007 S4 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-007](shots/7440-dock-stack-top-3d-1366-1366x768-08-finding-7.png)

### F-008 S4 7 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-008](shots/7440-dock-stack-top-3d-1366-1366x768-10-finding-8.png)

### F-009 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-009](shots/7440-dock-stack-top-3d-1920-1920x1080-02-finding-9.png)

### F-010 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-010](shots/7440-dock-stack-top-3d-1920-1920x1080-04-finding-10.png)

### F-011 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-011](shots/7440-dock-stack-top-3d-1920-1920x1080-06-finding-11.png)

### F-012 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-012](shots/7440-dock-stack-top-3d-1920-1920x1080-08-finding-12.png)

### F-013 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-013](shots/7440-dock-stack-top-3d-1920-1920x1080-10-finding-13.png)

### F-014 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-014](shots/7440-dock-stack-top-cabinet-1366-1366x768-02-finding-14.png)

### F-015 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-015](shots/7440-dock-stack-top-cabinet-1366-1366x768-04-finding-15.png)

### F-016 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-016](shots/7440-dock-stack-top-cabinet-1366-1366x768-06-finding-16.png)

### F-017 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-017](shots/7440-dock-stack-top-cabinet-1366-1366x768-08-finding-17.png)

### F-018 S4 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-018](shots/7440-dock-stack-top-cabinet-1920-1920x1080-02-finding-18.png)

### F-019 S4 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-019](shots/7440-dock-stack-top-cabinet-1920-1920x1080-04-finding-19.png)

### F-020 S4 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-020](shots/7440-dock-stack-top-cabinet-1920-1920x1080-06-finding-20.png)

### F-021 S4 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-021](shots/7440-dock-stack-top-cabinet-1920-1920x1080-08-finding-21.png)

### F-022 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-022](shots/7440-dock-stack-top-schematic-1366-1366x768-02-finding-22.png)

### F-023 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-023](shots/7440-dock-stack-top-schematic-1366-1366x768-04-finding-23.png)

### F-024 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-024](shots/7440-dock-stack-top-schematic-1366-1366x768-06-finding-24.png)

### F-025 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-025](shots/7440-dock-stack-top-schematic-1366-1366x768-08-finding-25.png)

### F-026 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-026](shots/7440-dock-stack-top-schematic-1920-1920x1080-02-finding-26.png)

### F-027 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-027](shots/7440-dock-stack-top-schematic-1920-1920x1080-04-finding-27.png)

### F-028 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-028](shots/7440-dock-stack-top-schematic-1920-1920x1080-06-finding-28.png)

### F-029 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-029](shots/7440-dock-stack-top-schematic-1920-1920x1080-08-finding-29.png)

### F-030 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `75-3d-heat-vents` at 1366x768. Kind: layout-maybe.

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
16. `expect "Vents and fans"`
17. `shot panel-empty`
18. `click_text "Add opening"`
19. `wait 10`
20. `shot add-menu`
21. `click_text "Filter fan, low on the door"`
22. `wait 10`
23. `click_text "Add opening"`
24. `wait 10`
25. `click_text "Grille, high on the right wall"`
26. `wait 20`
27. `expect "Filter fan"`
28. `expect "Grille, in the right wall"`
29. `shot added-before-run`
30. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-030](shots/75-3d-heat-vents-1366x768-04-finding-30.png)

### F-031 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `75-3d-heat-vents` at 1366x768. Kind: layout-maybe.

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
16. `expect "Vents and fans"`
17. `shot panel-empty`
18. `click_text "Add opening"`
19. `wait 10`
20. `shot add-menu`
21. `click_text "Filter fan, low on the door"`
22. `wait 10`
23. `click_text "Add opening"`
24. `wait 10`
25. `click_text "Grille, high on the right wall"`
26. `wait 20`
27. `expect "Filter fan"`
28. `expect "Grille, in the right wall"`
29. `shot added-before-run`
30. `check_layout`
31. `click_text Undo`
32. `wait 10`
33. `expect_not "Grille, in the right wall"`
34. `click_text Redo`
35. `wait 10`
36. `expect "Grille, in the right wall"`
37. `key ctrl+k`
38. `wait 6`
39. `text add exhaust fan`
40. `wait 8`
41. `key Enter`
42. `wait 20`
43. `expect "3  Fan"`
44. `shot added-by-command`
45. `click_text "2  Grille, in the right wall"`
46. `wait 10`
47. `expect "Free area"`
48. `click_text "1  Filter fan, in the door"`
49. `wait 10`
50. `expect "Blows"`
51. `expect "Height above floor"`
52. `shot fan-selected`
53. `click_text "Settings for the next run"`
54. `wait 10`
55. `click_text Quick`
56. `wait 10`
57. `click_text Simulate #2`
58. `wait_s 150`
59. `expect_not "Preliminary"`
60. `shot airflow-result`
61. `expect "Streamlines"`
62. `click 109 73`
63. `wait 6`
64. `expect "Flow: streamlines, scale 0 to 2 m/s"`
65. `shot airflow-key-help`
66. `click 109 73`
67. `wait 6`
68. `check_blank airflow-result`
69. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-031](shots/75-3d-heat-vents-1366x768-10-finding-31.png)

### F-032 S3 `from before your last change` not on screen

Scenario `75-3d-heat-vents` at 1366x768. Kind: expect.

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
16. `expect "Vents and fans"`
17. `shot panel-empty`
18. `click_text "Add opening"`
19. `wait 10`
20. `shot add-menu`
21. `click_text "Filter fan, low on the door"`
22. `wait 10`
23. `click_text "Add opening"`
24. `wait 10`
25. `click_text "Grille, high on the right wall"`
26. `wait 20`
27. `expect "Filter fan"`
28. `expect "Grille, in the right wall"`
29. `shot added-before-run`
30. `check_layout`
31. `click_text Undo`
32. `wait 10`
33. `expect_not "Grille, in the right wall"`
34. `click_text Redo`
35. `wait 10`
36. `expect "Grille, in the right wall"`
37. `key ctrl+k`
38. `wait 6`
39. `text add exhaust fan`
40. `wait 8`
41. `key Enter`
42. `wait 20`
43. `expect "3  Fan"`
44. `shot added-by-command`
45. `click_text "2  Grille, in the right wall"`
46. `wait 10`
47. `expect "Free area"`
48. `click_text "1  Filter fan, in the door"`
49. `wait 10`
50. `expect "Blows"`
51. `expect "Height above floor"`
52. `shot fan-selected`
53. `click_text "Settings for the next run"`
54. `wait 10`
55. `click_text Quick`
56. `wait 10`
57. `click_text Simulate #2`
58. `wait_s 150`
59. `expect_not "Preliminary"`
60. `shot airflow-result`
61. `expect "Streamlines"`
62. `click 109 73`
63. `wait 6`
64. `expect "Flow: streamlines, scale 0 to 2 m/s"`
65. `shot airflow-key-help`
66. `click 109 73`
67. `wait 6`
68. `check_blank airflow-result`
69. `check_layout`
70. `wait_s 5`
71. `shot after-run`
72. `expect "at free air; this run moves about"`
73. `move 170 560`
74. `wait 5`
75. `scroll 170 560 -200`
76. `wait 10`
77. `shot operating-point`
78. `scroll 170 560 200`
79. `wait 10`
80. `click_text "Cooling selection"`
81. `wait 10`
82. `click_text "40.0 °C"`
83. `key ctrl+a`
84. `text 37`
85. `key Enter`
86. `wait 20`
87. `shot cooling-card`
88. `click_text "Cooling selection"`
89. `wait 10`
90. `click_text Undo`
91. `wait 10`
92. `expect "Result out of date"`
93. `shot stale-after-edit`
94. `click 317 343`
95. `wait 6`
96. `expect "from before your last change"`

- Expected: a control or text containing `from before your last change`
- Saw: not found in the widget tree

![F-032](shots/75-3d-heat-vents-1366x768-15-finding-32.png)

### F-033 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `75-3d-heat-vents` at 1366x768. Kind: layout-maybe.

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
16. `expect "Vents and fans"`
17. `shot panel-empty`
18. `click_text "Add opening"`
19. `wait 10`
20. `shot add-menu`
21. `click_text "Filter fan, low on the door"`
22. `wait 10`
23. `click_text "Add opening"`
24. `wait 10`
25. `click_text "Grille, high on the right wall"`
26. `wait 20`
27. `expect "Filter fan"`
28. `expect "Grille, in the right wall"`
29. `shot added-before-run`
30. `check_layout`
31. `click_text Undo`
32. `wait 10`
33. `expect_not "Grille, in the right wall"`
34. `click_text Redo`
35. `wait 10`
36. `expect "Grille, in the right wall"`
37. `key ctrl+k`
38. `wait 6`
39. `text add exhaust fan`
40. `wait 8`
41. `key Enter`
42. `wait 20`
43. `expect "3  Fan"`
44. `shot added-by-command`
45. `click_text "2  Grille, in the right wall"`
46. `wait 10`
47. `expect "Free area"`
48. `click_text "1  Filter fan, in the door"`
49. `wait 10`
50. `expect "Blows"`
51. `expect "Height above floor"`
52. `shot fan-selected`
53. `click_text "Settings for the next run"`
54. `wait 10`
55. `click_text Quick`
56. `wait 10`
57. `click_text Simulate #2`
58. `wait_s 150`
59. `expect_not "Preliminary"`
60. `shot airflow-result`
61. `expect "Streamlines"`
62. `click 109 73`
63. `wait 6`
64. `expect "Flow: streamlines, scale 0 to 2 m/s"`
65. `shot airflow-key-help`
66. `click 109 73`
67. `wait 6`
68. `check_blank airflow-result`
69. `check_layout`
70. `wait_s 5`
71. `shot after-run`
72. `expect "at free air; this run moves about"`
73. `move 170 560`
74. `wait 5`
75. `scroll 170 560 -200`
76. `wait 10`
77. `shot operating-point`
78. `scroll 170 560 200`
79. `wait 10`
80. `click_text "Cooling selection"`
81. `wait 10`
82. `click_text "40.0 °C"`
83. `key ctrl+a`
84. `text 37`
85. `key Enter`
86. `wait 20`
87. `shot cooling-card`
88. `click_text "Cooling selection"`
89. `wait 10`
90. `click_text Undo`
91. `wait 10`
92. `expect "Result out of date"`
93. `shot stale-after-edit`
94. `click 317 343`
95. `wait 6`
96. `expect "from before your last change"`
97. `shot stale-help`
98. `click 317 343`
99. `wait 6`
100. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-033](shots/75-3d-heat-vents-1366x768-17-finding-33.png)

### F-034 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `75-3d-heat-vents` at 1366x768. Kind: layout-maybe.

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
16. `expect "Vents and fans"`
17. `shot panel-empty`
18. `click_text "Add opening"`
19. `wait 10`
20. `shot add-menu`
21. `click_text "Filter fan, low on the door"`
22. `wait 10`
23. `click_text "Add opening"`
24. `wait 10`
25. `click_text "Grille, high on the right wall"`
26. `wait 20`
27. `expect "Filter fan"`
28. `expect "Grille, in the right wall"`
29. `shot added-before-run`
30. `check_layout`
31. `click_text Undo`
32. `wait 10`
33. `expect_not "Grille, in the right wall"`
34. `click_text Redo`
35. `wait 10`
36. `expect "Grille, in the right wall"`
37. `key ctrl+k`
38. `wait 6`
39. `text add exhaust fan`
40. `wait 8`
41. `key Enter`
42. `wait 20`
43. `expect "3  Fan"`
44. `shot added-by-command`
45. `click_text "2  Grille, in the right wall"`
46. `wait 10`
47. `expect "Free area"`
48. `click_text "1  Filter fan, in the door"`
49. `wait 10`
50. `expect "Blows"`
51. `expect "Height above floor"`
52. `shot fan-selected`
53. `click_text "Settings for the next run"`
54. `wait 10`
55. `click_text Quick`
56. `wait 10`
57. `click_text Simulate #2`
58. `wait_s 150`
59. `expect_not "Preliminary"`
60. `shot airflow-result`
61. `expect "Streamlines"`
62. `click 109 73`
63. `wait 6`
64. `expect "Flow: streamlines, scale 0 to 2 m/s"`
65. `shot airflow-key-help`
66. `click 109 73`
67. `wait 6`
68. `check_blank airflow-result`
69. `check_layout`
70. `wait_s 5`
71. `shot after-run`
72. `expect "at free air; this run moves about"`
73. `move 170 560`
74. `wait 5`
75. `scroll 170 560 -200`
76. `wait 10`
77. `shot operating-point`
78. `scroll 170 560 200`
79. `wait 10`
80. `click_text "Cooling selection"`
81. `wait 10`
82. `click_text "40.0 °C"`
83. `key ctrl+a`
84. `text 37`
85. `key Enter`
86. `wait 20`
87. `shot cooling-card`
88. `click_text "Cooling selection"`
89. `wait 10`
90. `click_text Undo`
91. `wait 10`
92. `expect "Result out of date"`
93. `shot stale-after-edit`
94. `click 317 343`
95. `wait 6`
96. `expect "from before your last change"`
97. `shot stale-help`
98. `click 317 343`
99. `wait 6`
100. `check_layout`
101. `key ctrl+k`
102. `wait 6`
103. `text preferences`
104. `wait 8`
105. `key Enter`
106. `wait 10`
107. `click_text Light`
108. `wait 10`
109. `key Escape`
110. `wait 20`
111. `shot airflow-light`
112. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-034](shots/75-3d-heat-vents-1366x768-19-finding-34.png)

### F-035 S3 `from before your last change` not on screen

Scenario `75-3d-heat-vents` at 1920x1080. Kind: expect.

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
16. `expect "Vents and fans"`
17. `shot panel-empty`
18. `click_text "Add opening"`
19. `wait 10`
20. `shot add-menu`
21. `click_text "Filter fan, low on the door"`
22. `wait 10`
23. `click_text "Add opening"`
24. `wait 10`
25. `click_text "Grille, high on the right wall"`
26. `wait 20`
27. `expect "Filter fan"`
28. `expect "Grille, in the right wall"`
29. `shot added-before-run`
30. `check_layout`
31. `click_text Undo`
32. `wait 10`
33. `expect_not "Grille, in the right wall"`
34. `click_text Redo`
35. `wait 10`
36. `expect "Grille, in the right wall"`
37. `key ctrl+k`
38. `wait 6`
39. `text add exhaust fan`
40. `wait 8`
41. `key Enter`
42. `wait 20`
43. `expect "3  Fan"`
44. `shot added-by-command`
45. `click_text "2  Grille, in the right wall"`
46. `wait 10`
47. `expect "Free area"`
48. `click_text "1  Filter fan, in the door"`
49. `wait 10`
50. `expect "Blows"`
51. `expect "Height above floor"`
52. `shot fan-selected`
53. `click_text "Settings for the next run"`
54. `wait 10`
55. `click_text Quick`
56. `wait 10`
57. `click_text Simulate #2`
58. `wait_s 150`
59. `expect_not "Preliminary"`
60. `shot airflow-result`
61. `expect "Streamlines"`
62. `click 109 73`
63. `wait 6`
64. `expect "Flow: streamlines, scale 0 to 2 m/s"`
65. `shot airflow-key-help`
66. `click 109 73`
67. `wait 6`
68. `check_blank airflow-result`
69. `check_layout`
70. `wait_s 5`
71. `shot after-run`
72. `expect "at free air; this run moves about"`
73. `move 170 560`
74. `wait 5`
75. `scroll 170 560 -200`
76. `wait 10`
77. `shot operating-point`
78. `scroll 170 560 200`
79. `wait 10`
80. `click_text "Cooling selection"`
81. `wait 10`
82. `click_text "40.0 °C"`
83. `key ctrl+a`
84. `text 37`
85. `key Enter`
86. `wait 20`
87. `shot cooling-card`
88. `click_text "Cooling selection"`
89. `wait 10`
90. `click_text Undo`
91. `wait 10`
92. `expect "Result out of date"`
93. `shot stale-after-edit`
94. `click 317 343`
95. `wait 6`
96. `expect "from before your last change"`

- Expected: a control or text containing `from before your last change`
- Saw: not found in the widget tree

![F-035](shots/75-3d-heat-vents-1920x1080-13-finding-35.png)

### F-036 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7650-wire-runs-count-1366x768` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text 3D`
4. `wait 40`
5. `key ctrl+k`
6. `wait 3`
7. `text wire runs`
8. `wait 4`
9. `key Enter`
10. `wait 40`
11. `expect " drawn, "`
12. `expect "inside this cabinet"`
13. `shot count-line`
14. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '12   750 mm' over 'Not drawn (22)'

![F-036](shots/7650-wire-runs-count-1366x768-1366x768-02-finding-36.png)

### F-037 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-037](shots/77-3d-heat-vents-hover-1366x768-03-finding-37.png)

### F-038 S3 `No room for a copy` not on screen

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

![F-038](shots/9431-3d-flag-on-device-1920x1080-1920x1080-02-finding-38.png)

### F-039 S3 `Locate` not on screen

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

![F-039](shots/9431-3d-flag-on-device-1920x1080-1920x1080-05-finding-39.png)

### F-040 S3 `Waive` not on screen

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

![F-040](shots/9431-3d-flag-on-device-1920x1080-1920x1080-06-finding-40.png)

### F-041 S3 step failed: click_text Locate Button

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

![F-041](shots/9431-3d-flag-on-device-1920x1080-1920x1080-08-finding-41.png)

### F-042 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9520-cooling-follows-enclosure-record` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-cooling-spec-catalogue.novo`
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
22. `move 700 650`
23. `wait 10`
24. `click_text "Cooling selection"`
25. `wait 10`
26. `shot catalogue-size`
27. `expect "Enclosure size: catalogue."`
28. `expect "(estimate)"`
29. `expect_not "not a measurement of your cabinet"`
30. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Off' over ''

![F-042](shots/9520-cooling-follows-enclosure-record-1366x768-02-finding-42.png)

### F-043 S3 step failed: click_text Cancel

Scenario `9521-cooling-enclosure-record-missing-depth` at 1366x768. Kind: step.

Steps:

1. `open qa/fixtures/cabinet-cooling-spec-no-depth.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`

- Expected: the step runs
- Saw: no enabled widget labelled `Cancel` (match 1)

![F-043](shots/9521-cooling-enclosure-record-missing-depth-1366x768-01-finding-43.png)

### F-044 S3 step failed: click_text Cancel

Scenario `9521-cooling-enclosure-record-missing-depth` at 1920x1080. Kind: step.

Steps:

1. `open qa/fixtures/cabinet-cooling-spec-no-depth.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`

- Expected: the step runs
- Saw: no enabled widget labelled `Cancel` (match 1)

![F-044](shots/9521-cooling-enclosure-record-missing-depth-1920x1080-01-finding-44.png)

### F-045 S3 `about 38 mm` not on screen

Scenario `98-thin-fan-warning` at 1366x768. Kind: expect.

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
20. `expect_not "fan only"`
21. `shot normal-fan`
22. `click_text "150 mm"`
23. `key ctrl+a`
24. `text 20`
25. `key Enter`
26. `wait 10`
27. `expect "Opening 1: fan only 20 mm across"`
28. `shot thin-fan-warned`
29. `click 317 343`
30. `wait 6`
31. `expect "about 38 mm"`

- Expected: a control or text containing `about 38 mm`
- Saw: not found in the widget tree

![F-045](shots/98-thin-fan-warning-1366x768-03-finding-45.png)

### F-046 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `98-thin-fan-warning` at 1366x768. Kind: layout-maybe.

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
20. `expect_not "fan only"`
21. `shot normal-fan`
22. `click_text "150 mm"`
23. `key ctrl+a`
24. `text 20`
25. `key Enter`
26. `wait 10`
27. `expect "Opening 1: fan only 20 mm across"`
28. `shot thin-fan-warned`
29. `click 317 343`
30. `wait 6`
31. `expect "about 38 mm"`
32. `shot thin-fan-help`
33. `click 317 343`
34. `wait 6`
35. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-046](shots/98-thin-fan-warning-1366x768-05-finding-46.png)

### F-047 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `98-thin-fan-warning` at 1366x768. Kind: layout-maybe.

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
20. `expect_not "fan only"`
21. `shot normal-fan`
22. `click_text "150 mm"`
23. `key ctrl+a`
24. `text 20`
25. `key Enter`
26. `wait 10`
27. `expect "Opening 1: fan only 20 mm across"`
28. `shot thin-fan-warned`
29. `click 317 343`
30. `wait 6`
31. `expect "about 38 mm"`
32. `shot thin-fan-help`
33. `click 317 343`
34. `wait 6`
35. `check_layout`
36. `move 170 560`
37. `wait 5`
38. `scroll 170 560 -300`
39. `wait 10`
40. `shot thin-fan-warning-text`
41. `scroll 170 560 300`
42. `wait 10`
43. `click_text "20 mm"`
44. `key ctrl+a`
45. `text 40`
46. `key Enter`
47. `wait 10`
48. `expect_not "fan only"`
49. `shot fan-40-not-warned`
50. `click_text "Add opening"`
51. `wait 10`
52. `click_text "Grille, high on the right wall"`
53. `wait 20`
54. `shot grille-added`
55. `click_text "100 mm"`
56. `key ctrl+a`
57. `text 20`
58. `key Enter`
59. `wait 10`
60. `expect_not "fan only"`
61. `shot thin-grille-not-warned`
62. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Strength' over ''

![F-047](shots/98-thin-fan-warning-1366x768-10-finding-47.png)

### F-048 S3 `about 38 mm` not on screen

Scenario `98-thin-fan-warning` at 1920x1080. Kind: expect.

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
20. `expect_not "fan only"`
21. `shot normal-fan`
22. `click_text "150 mm"`
23. `key ctrl+a`
24. `text 20`
25. `key Enter`
26. `wait 10`
27. `expect "Opening 1: fan only 20 mm across"`
28. `shot thin-fan-warned`
29. `click 317 343`
30. `wait 6`
31. `expect "about 38 mm"`

- Expected: a control or text containing `about 38 mm`
- Saw: not found in the widget tree

![F-048](shots/98-thin-fan-warning-1920x1080-03-finding-48.png)

### F-049 S3 `No project is open` not on screen

Scenario `9860-command-search-greyed-says-why` at 1366x768. Kind: expect.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text save as`
6. `wait 8`
7. `shot greyed-row`
8. `key Enter`
9. `wait 8`
10. `expect "No project is open"`

- Expected: a control or text containing `No project is open`
- Saw: not found in the widget tree

![F-049](shots/9860-command-search-greyed-says-why-1366x768-02-finding-49.png)

### F-050 S3 `No project is open` not on screen

Scenario `9860-command-search-greyed-says-why` at 1920x1080. Kind: expect.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text save as`
6. `wait 8`
7. `shot greyed-row`
8. `key Enter`
9. `wait 8`
10. `expect "No project is open"`

- Expected: a control or text containing `No project is open`
- Saw: not found in the widget tree

![F-050](shots/9860-command-search-greyed-says-why-1920x1080-02-finding-50.png)

### F-051 S3 `No project is open` not on screen

Scenario `9871-export-centre-without-project` at 1366x768. Kind: expect.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text export`
6. `wait 8`
7. `key Enter`
8. `wait 12`
9. `expect "No project is open"`

- Expected: a control or text containing `No project is open`
- Saw: not found in the widget tree

![F-051](shots/9871-export-centre-without-project-1366x768-01-finding-51.png)

### F-052 S3 `No project is open` not on screen

Scenario `9871-export-centre-without-project` at 1920x1080. Kind: expect.

Steps:

1. `fresh`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text export`
6. `wait 8`
7. `key Enter`
8. `wait 12`
9. `expect "No project is open"`

- Expected: a control or text containing `No project is open`
- Saw: not found in the widget tree

![F-052](shots/9871-export-centre-without-project-1920x1080-01-finding-52.png)

### F-053 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-053](shots/9942-docked-windows-import-rails-3d-strip-1920x1080-05-finding-53.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
