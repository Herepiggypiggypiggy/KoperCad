# Evidence for PR 4 (wiring follow-up)

source at git f9c49358 (f9c493586a399e9ba7924eb521a1412b00cde271)

Run on this exact source at 1366x768 and 1920x1080: 2846, 2847, 2848 (new, pictures in pictures/), the terminal group (31 runs) and wire-numbering (4 runs).

## Where the user finds each change
- Dropped proposals: place a part next to another (Ctrl+K mcb3, then km3 below), press Escape twice or Ctrl+Z; the status bar says "3 proposed connections dropped (place the part again to see them)". While a tool hint is up the hint comes first; the line is then in the Recent hover of the idle status hint. Pictures: pictures/2847-*.
- Strip Up/Down: select terminals, press Up or Down; the status bar says "Moved N terminals to strip +CAB-X2" (pictures/2846-*-strip-up). Down at strip 1 says "Already on the lowest strip number" only when no lower strip exists (other errors keep their reason).
- Move terminal down and Renumber: Ctrl+K, or the Terminals drawer (Order and style, Renumber terminals); "Moved 2 terminals down", "Renumbered N of M terminals, now 1..M" or "Terminals are already in order" (pictures/2846-*).
- Right-click on a free pin: the part's own menu, not the empty-canvas menu (pictures/2848-*, both menus pictured).

## Baseline on clean main
Two terminal scenarios fail here and fail the same way on clean main (92647ef7); the clean-main reports and pictures are in baseline-main/:
- 2423-pin-offer-dont-ask-1920 (1920x1080): `Name the terminals like the pins` not on screen
- 7374-terminal-right-click (1366x768): `Disconnect terminals` and `Strip number` not on screen

## recent-hover
Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).
| Dropped wire proposals say so on the status bar (and in its Recent hover) (2847-dropped-proposals-recent-hover) | Schematic | 1366x768 | pass | - | 2 |
| Dropped wire proposals say so on the status bar (and in its Recent hover) (2847-dropped-proposals-recent-hover) | Schematic | 1920x1080 | pass | - | 2 |

## right-click-free-pin
Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).
| Right-click on a free pin opens the part's own menu (2848-right-click-free-pin-part-menu) | Schematic | 1366x768 | pass | - | 2 |
| Right-click on a free pin opens the part's own menu (2848-right-click-free-pin-part-menu) | Schematic | 1920x1080 | pass | - | 2 |

## terminal-strip-moves
Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).
| Terminal strip: Move down and Renumber say what happened (2846-terminal-strip-moves-say-what-happened) | Terminals | 1366x768 | pass | - | 4 |
| Terminal strip: Move down and Renumber say what happened (2846-terminal-strip-moves-say-what-happened) | Terminals | 1920x1080 | pass | F-001 | 5 |

## terminal
Platform linux, window sizes 1366x768, 1920x1080. 31 run(s): 29 passed, 2 failed; 8 finding(s) (3 blocking, S1 to S3).
| Rename terminals opens docked right, folds, and its close button with text typed cancels (1366x768) (1146-terminal-edit-docks-folds-and-cancels) | Windows | 1366x768 | pass | - | 5 |
| The Terminals drawer can be dragged taller (16170-terminals-drawer-resize) | Terminals | 1366x768 | pass | - | 2 |
| The Terminals drawer can be dragged taller (16171-terminals-drawer-resize-1920) | Terminals | 1920x1080 | pass | - | 2 |
| Route all: wires run through the ducts and end on their terminals (1650-route-all-ducts-terminals) | Cabinet | 1366x768 | pass | - | 2 |
| Route all: wires run through the ducts and end on their terminals (1650-route-all-ducts-terminals) | Cabinet | 1920x1080 | pass | - | 2 |
| Docked forms: Rename terminals opens at a sensible height (1923-docked-rename-terminals) | Windows | 1366x768 | pass | - | 1 |
| Docked forms: Rename terminals opens at a sensible height (1923-docked-rename-terminals) | Windows | 1920x1080 | pass | F-001 | 2 |
| Place all after clearing the plate keeps breakers above relays above terminals (20100-place-all-zones-after-clearing) | Cabinet | 1366x768 | pass | - | 2 |
| Place all after clearing the plate keeps breakers above relays above terminals (20100-place-all-zones-after-clearing) | Cabinet | 1920x1080 | pass | - | 2 |
| Part terminals: assigning a part offers the usual pin names (1366x768) (2416-pin-offer) | Parts | 1366x768 | pass | - | 6 |
| Part terminals: assigning a part offers the usual pin names (1920x1080) (2417-pin-offer-1920) | Parts | 1920x1080 | pass | - | 6 |
| Part terminals: Keep the part's names closes the offer and changes nothing (1366x768) (2418-pin-offer-keep) | Parts | 1366x768 | pass | - | 2 |
| Part terminals: Keep the part's names closes the offer and changes nothing (1920x1080) (2419-pin-offer-keep-1920) | Parts | 1920x1080 | pass | - | 2 |
| Part terminals: do not ask again switches the offer off for the project and Project > Rules switches it on (1366x768) (2422-pin-offer-dont-ask) | Parts | 1366x768 | pass | - | 6 |
| Part terminals: do not ask again switches the offer off for the project and Project > Rules switches it on (1920x1080) (2423-pin-offer-dont-ask-1920) | Parts | 1920x1080 | fail | F-002 | 7 |
| Rename terminals: both fields are on screen and the form is not clipped (2835-rename-terminals-both-fields) | Windows | 1366x768 | pass | - | 1 |
| Rename terminals: both fields are on screen and the form is not clipped (2835-rename-terminals-both-fields) | Windows | 1920x1080 | pass | F-003 | 2 |
| Terminal strip: Move down and Renumber say what happened (2846-terminal-strip-moves-say-what-happened) | Terminals | 1366x768 | pass | - | 4 |
| Terminal strip: Move down and Renumber say what happened (2846-terminal-strip-moves-say-what-happened) | Terminals | 1920x1080 | pass | F-004 | 5 |
| Set location for several devices, then terminals land on strips by kind (69-set-location-and-strips) | Terminals | 1366x768 | pass | - | 5 |
| Set location for several devices, then terminals land on strips by kind (70-set-location-and-strips-1920) | Terminals | 1920x1080 | pass | - | 5 |
| Terminal rows: Draw no longer lists them, the terminal right-click menu does (7374-terminal-right-click) | Terminals | 1366x768 | fail | F-005, F-006 | 6 |
| Terminal rows: Draw no longer lists them, the terminal right-click menu does (7375-terminal-right-click-1920) | Terminals | 1920x1080 | pass | - | 4 |
| Terminals drawer: the toolbar is one row, so the strip keeps its rows (9202-terminals-toolbar-one-row) | Terminals | 1366x768 | pass | - | 5 |
| Terminals drawer: the toolbar is one row at 1920x1080 too (9203-terminals-toolbar-one-row-1920) | Terminals | 1920x1080 | pass | - | 5 |
| Wiring: a wire too large for its terminal is a red triangle on the wire end (9450-wire-end-triangle) | Check | 1366x768 | pass | - | 3 |
| Wiring: a wire too large for its terminal is a red triangle on the wire end (9450-wire-end-triangle) | Check | 1920x1080 | pass | - | 3 |
| A refused terminal edit is a transient triangle in the canvas corner, not a toast (9481-refused-edit-triangle-1366) | Schematic | 1366x768 | pass | - | 3 |
| A refused terminal edit is a transient triangle in the canvas corner, not a toast (9483-refused-edit-triangle-1920) | Schematic | 1920x1080 | pass | - | 3 |
| Docked windows: EPLAN import, rails and ducts, terminal rename, 3D align strip and calculations stay on screen (9942-docked-windows-import-rails-3d-strip) | Windows | 1366x768 | pass | F-007 | 5 |
| Docked windows: EPLAN import, rails and ducts, terminal rename, 3D align strip and calculations stay on screen (9942-docked-windows-import-rails-3d-strip) | Windows | 1920x1080 | pass | F-008 | 5 |

## wire-numbering
Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 4 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).
| Wire numbering: the Numbers tab lists every net, type, fix, unlock (24-wire-numbering-table) | Schematic | 1366x768 | pass | - | 8 |
| Wire numbering: the Numbers tab lists every net, type, fix, unlock (24-wire-numbering-table) | Schematic | 1920x1080 | pass | - | 8 |
| Wire numbering: nets on a revision-locked page are left alone (25-wire-numbering-locked-page) | Schematic | 1366x768 | pass | - | 2 |
| Wire numbering: nets on a revision-locked page are left alone (25-wire-numbering-locked-page) | Schematic | 1920x1080 | pass | - | 2 |

