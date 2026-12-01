# Evidence for PR 3 (wiring follow-up)

source at git c22577bd (c22577bd30d8c8ec1fd4cca4afa29b53376db31e)

Pictures for both sizes (1366x768 and 1920x1080) are on the project mount under qa/pr-wiring-pr3-c22577bd/<scenario>/shots.

## 9941
Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 4 finding(s) (0 blocking, S1 to S3).
| Docked windows: macros, wire numbering, enclosure size and enclosure list reach their buttons (9941-docked-windows-reach-their-buttons) | Windows | 1366x768 | pass | F-001, F-002 | 8 |
| Docked windows: macros, wire numbering, enclosure size and enclosure list reach their buttons (9941-docked-windows-reach-their-buttons) | Windows | 1920x1080 | pass | F-003, F-004 | 8 |

## autopilot-list
Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).
| Autopilot: the group list gets the dock's height and its first row can be opened (2842-autopilot-list-has-room) | Reports | 1366x768 | pass | - | 2 |
| Autopilot: the group list gets the dock's height and its first row can be opened (2842-autopilot-list-has-room) | Reports | 1920x1080 | pass | - | 2 |

## numbering-conflict
Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).
| Wire numbering: Conflicts rows name the problem, not only its kind (2837-numbering-conflict-text) | Schematic | 1366x768 | pass | - | 1 |
| Wire numbering: Conflicts rows name the problem at 1920x1080 (2839-numbering-conflict-text-1920) | Schematic | 1920x1080 | pass | - | 1 |

## numbering-window
Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).
| Wire numbering: scheme, scope and order controls wrap inside the docked window (2836-numbering-window-fits) | Schematic | 1366x768 | pass | - | 2 |
| Wire numbering: scheme, scope and order controls wrap inside the docked window (2836-numbering-window-fits) | Schematic | 1920x1080 | pass | - | 2 |

## open-ends-flag
Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).
| A wire open at both ends shows one triangle at each cap (2841-open-ends-flag-each-cap) | Schematic | 1366x768 | pass | - | 1 |
| A wire open at both ends shows one triangle at each cap (2841-open-ends-flag-each-cap) | Schematic | 1920x1080 | pass | - | 1 |

## preferences-panel
Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).
| Preferences: the docked panel is tall enough to reach every row, and the rest scrolls (2840-preferences-panel-height) | Windows | 1366x768 | pass | - | 1 |
| Preferences: the docked panel is tall enough to reach every row, and the rest scrolls (2840-preferences-panel-height) | Windows | 1920x1080 | pass | - | 1 |

## rename-terminals
Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 4 passed, 0 failed; 2 finding(s) (0 blocking, S1 to S3).
| Docked forms: Rename terminals opens at a sensible height (1923-docked-rename-terminals) | Windows | 1366x768 | pass | - | 1 |
| Docked forms: Rename terminals opens at a sensible height (1923-docked-rename-terminals) | Windows | 1920x1080 | pass | F-001 | 2 |
| Rename terminals: both fields are on screen and the form is not clipped (2835-rename-terminals-both-fields) | Windows | 1366x768 | pass | - | 1 |
| Rename terminals: both fields are on screen and the form is not clipped (2835-rename-terminals-both-fields) | Windows | 1920x1080 | pass | F-002 | 2 |

## wire-numbering
Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 4 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).
| Wire numbering: the Numbers tab lists every net, type, fix, unlock (24-wire-numbering-table) | Schematic | 1366x768 | pass | - | 8 |
| Wire numbering: the Numbers tab lists every net, type, fix, unlock (24-wire-numbering-table) | Schematic | 1920x1080 | pass | - | 8 |
| Wire numbering: nets on a revision-locked page are left alone (25-wire-numbering-locked-page) | Schematic | 1366x768 | pass | - | 2 |
| Wire numbering: nets on a revision-locked page are left alone (25-wire-numbering-locked-page) | Schematic | 1920x1080 | pass | - | 2 |


## Note on this head
Pictures in `pictures/` are from the scenario runs at source c22577bd (9941, 24, 25, 2840, 2841, 2842, 2837/2839; both sizes). Code changed after that run only in the typed wire number check (signs allowed: -W1 and +1 are numbers a scheme can produce; a bare sign is refused) and the cable length minimum (now 0.05 m); unit tests, fmt and clippy pass. Scenario 25 keeps its "page locked (A)" checks on the Numbers tab and the title block.
