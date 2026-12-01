Run with source at git 9b3901d1 (this PR's code). Sizes 1366x768, 1920x1080, plus 960x640 for scenario 21262.

# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 9 run(s): 9 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796145143 (unix time), source at git 9b3901d162.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Cabinet: Place all says why it could not use an empty rail (21260-place-all-reuses-empty-rail) | Cabinet | 1366x768 | pass | - | 2 |
| Cabinet: Place all says why it could not use an empty rail (21260-place-all-reuses-empty-rail) | Cabinet | 1920x1080 | pass | - | 2 |
| Cabinet: Place all moves the first row onto a hand-added empty rail (21261-place-all-reuses-empty-rail-fits) | Cabinet | 1366x768 | pass | - | 3 |
| Cabinet: Place all moves the first row onto a hand-added empty rail (21261-place-all-reuses-empty-rail-fits) | Cabinet | 1920x1080 | pass | - | 3 |
| Cabinet: the docked Rails and ducts window keeps Trim and Cut to length in view (21262-rails-window-docked-trim-cut) | Cabinet | 1366x768 | pass | - | 2 |
| Cabinet: the docked Rails and ducts window keeps Trim and Cut to length in view (21262-rails-window-docked-trim-cut) | Cabinet | 1920x1080 | pass | - | 2 |
| Cabinet: the docked Rails and ducts window keeps Trim and Cut to length in view (21262-rails-window-docked-trim-cut) | Cabinet | 960x640 | pass | F-001 | 3 |
| Cabinet: the plate draws its wiring openings and says the ring is a planning value (21263-plate-shows-wiring-openings-1366) | Cabinet | 1366x768 | pass | - | 2 |
| Cabinet: the plate draws its wiring openings and says the ring is a planning value (21264-plate-shows-wiring-openings-1920) | Cabinet | 1920x1080 | pass | - | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Cabinet | 960x640 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/21262-rails-window-docked-trim-cut-960x640-02-finding-1.png |

### F-001 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `21262-rails-window-docked-trim-cut` at 960x640. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-unplaced-plate.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Rails and ducts"`
6. `wait 10`
7. `click_text "Add duct"`
8. `wait 10`
9. `shot docked`
10. `expect "Trim at point"`
11. `expect "Cut to length"`
12. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Vents and fans' over 'Undo'; 'Table' over ''; 'Table' over 'Help'

![F-001](shots/21262-rails-window-docked-trim-cut-960x640-02-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
