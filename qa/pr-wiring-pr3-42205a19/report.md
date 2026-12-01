# Evidence for PR 3 (wiring follow-up)

source at git 42205a19 (42205a194deba0879eef2435b0a3e9b7a55d10ad)

Every scenario below ran on this exact source, at 1366x768 and 1920x1080. Pictures: pictures/.

## 9941
Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 4 finding(s) (0 blocking, S1 to S3).
| Docked windows: macros, wire numbering, enclosure size and enclosure list reach their buttons (9941-docked-windows-reach-their-buttons) | Windows | 1366x768 | pass | F-001, F-002, F-003 | 9 |
| Docked windows: macros, wire numbering, enclosure size and enclosure list reach their buttons (9941-docked-windows-reach-their-buttons) | Windows | 1920x1080 | pass | F-004 | 7 |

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


## Why scenarios 24 and 25 changed, and the Number action
- The merged change that numbers wires on placement is #2023 (commit 503cec4e0, `crates/novo-app/src/app/macro_actions.rs`: "The wires it brought are numbered by the engine"). It was merged after #2020, whose head still passed 24 with the old expectations. It is intended: a placed macro arrives with numbered wires, so the Preview of a fresh project has "Nothing to change". It is not a hidden regression.
- The Number action keeps a scenario: 2843 (1366x768) and 2844 (1920x1080). A prefix `W` makes the placed numbers off-scheme, "Also fix off-scheme" plus Project scope, then the Number button replaces all 14: the window then lists W1.. and the status line says "14 renumbered". Both pass; the code is the same source 42205a19, only qa files are added on top.

## 2843 and 2844 (new)
Platform linux. 2 run(s): 2 passed, 0 failed (1366x768 and 1920x1080); pictures `pictures/2843-*`, `pictures/2844-*`. Scenario 24 and 25 re-run in the same session: 4 run(s), 0 failed.
