# Evidence for PR 4 (wiring follow-up)

source at git 2914d0a0 (2914d0a0af5bb0e348f55849ccd42b2fe432024c)

Scenario groups run on this exact source at 1366x768 and 1920x1080: terminal (29 runs), wire-numbering (4), 1923 (4), rename-terminals (4).

Baseline on clean main (origin/main 92647ef7): the two failures below fail the same way there, so they are not this PR's:
- 2423-pin-offer-dont-ask-1920: `Name the terminals like the pins` not on screen (fails on clean main too)
- 7374-terminal-right-click at 1366x768: `Disconnect terminals` and `Strip number` not on screen (fails on clean main too)

All other runs pass. This PR changes messages and status lines (dropped proposals, strip moves, renumber) that are covered by unit tests, not by a picture: the status bar shows the placing hint over a fresh message while a tool is active, so the dropped-proposals line is in the message log and the Recent hover.

## 1923
Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 4 passed, 0 failed; 2 finding(s) (0 blocking, S1 to S3).
| Docked forms: a long form, a short form and two at once open at a sensible height (1923-docked-forms-open-height) | Windows | 1366x768 | pass | F-001 | 4 |
| Docked forms: a long form, a short form and two at once open at a sensible height (1923-docked-forms-open-height) | Windows | 1920x1080 | pass | - | 3 |
| Docked forms: Rename terminals opens at a sensible height (1923-docked-rename-terminals) | Windows | 1366x768 | pass | - | 1 |
| Docked forms: Rename terminals opens at a sensible height (1923-docked-rename-terminals) | Windows | 1920x1080 | pass | F-002 | 2 |

## rename-terminals
Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 4 passed, 0 failed; 2 finding(s) (0 blocking, S1 to S3).
| Docked forms: Rename terminals opens at a sensible height (1923-docked-rename-terminals) | Windows | 1366x768 | pass | - | 1 |
| Docked forms: Rename terminals opens at a sensible height (1923-docked-rename-terminals) | Windows | 1920x1080 | pass | F-001 | 2 |
| Rename terminals: both fields are on screen and the form is not clipped (2835-rename-terminals-both-fields) | Windows | 1366x768 | pass | - | 1 |
| Rename terminals: both fields are on screen and the form is not clipped (2835-rename-terminals-both-fields) | Windows | 1920x1080 | pass | F-002 | 2 |

## terminal
Platform linux, window sizes 1366x768, 1920x1080. 29 run(s): 27 passed, 2 failed; 7 finding(s) (3 blocking, S1 to S3).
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
| Set location for several devices, then terminals land on strips by kind (69-set-location-and-strips) | Terminals | 1366x768 | pass | - | 5 |
| Set location for several devices, then terminals land on strips by kind (70-set-location-and-strips-1920) | Terminals | 1920x1080 | pass | - | 5 |
| Terminal rows: Draw no longer lists them, the terminal right-click menu does (7374-terminal-right-click) | Terminals | 1366x768 | fail | F-004, F-005 | 6 |
| Terminal rows: Draw no longer lists them, the terminal right-click menu does (7375-terminal-right-click-1920) | Terminals | 1920x1080 | pass | - | 4 |
| Terminals drawer: the toolbar is one row, so the strip keeps its rows (9202-terminals-toolbar-one-row) | Terminals | 1366x768 | pass | - | 5 |
| Terminals drawer: the toolbar is one row at 1920x1080 too (9203-terminals-toolbar-one-row-1920) | Terminals | 1920x1080 | pass | - | 5 |
| Wiring: a wire too large for its terminal is a red triangle on the wire end (9450-wire-end-triangle) | Check | 1366x768 | pass | - | 3 |
| Wiring: a wire too large for its terminal is a red triangle on the wire end (9450-wire-end-triangle) | Check | 1920x1080 | pass | - | 3 |
| A refused terminal edit is a transient triangle in the canvas corner, not a toast (9481-refused-edit-triangle-1366) | Schematic | 1366x768 | pass | - | 3 |
| A refused terminal edit is a transient triangle in the canvas corner, not a toast (9483-refused-edit-triangle-1920) | Schematic | 1920x1080 | pass | - | 3 |
| Docked windows: EPLAN import, rails and ducts, terminal rename, 3D align strip and calculations stay on screen (9942-docked-windows-import-rails-3d-strip) | Windows | 1366x768 | pass | F-006 | 5 |
| Docked windows: EPLAN import, rails and ducts, terminal rename, 3D align strip and calculations stay on screen (9942-docked-windows-import-rails-3d-strip) | Windows | 1920x1080 | pass | F-007 | 5 |

## wire-numbering
Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 4 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).
| Wire numbering: the Numbers tab lists every net, type, fix, unlock (24-wire-numbering-table) | Schematic | 1366x768 | pass | - | 8 |
| Wire numbering: the Numbers tab lists every net, type, fix, unlock (24-wire-numbering-table) | Schematic | 1920x1080 | pass | - | 8 |
| Wire numbering: nets on a revision-locked page are left alone (25-wire-numbering-locked-page) | Schematic | 1366x768 | pass | - | 2 |
| Wire numbering: nets on a revision-locked page are left alone (25-wire-numbering-locked-page) | Schematic | 1920x1080 | pass | - | 2 |

