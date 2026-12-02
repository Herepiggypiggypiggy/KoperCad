# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 10 run(s): 10 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/ctarget/debug/kopercad`, built 1796219506 (unix time), source at git 52f291c1.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Properties of the selection opens docked right, folds and unfolds (1366x768) (1145-selection-sheet-docks-and-folds) | Windows | 1366x768 | pass | - | 3 |
| Ask Claude: the agree box stays off until the notice has been scrolled into view (17-ask-claude-agree-gate) | Assistant | 1366x600 | pass | F-001 | 3 |
| Inspector: selecting a device keeps the sheet and the title block clear, and Properties opens below the menu bar (17-inspector-sheet-cover) | Schematic | 1366x768 | pass | - | 4 |
| Pages: new page after this sorts in place, structure filter, Properties refuses a dot (20160-pages-and-coil-click) | Schematic | 1366x768 | pass | - | 6 |
| R makes the wire turn the other way out of a pin (21281-r-flips-the-elbow-out-of-a-pin) | Schematic | 1366x768 | pass | - | 1 |
| R makes the wire turn the other way out of a pin (1920) (21282-r-flips-the-elbow-out-of-a-pin-1920) | Schematic | 1920x1080 | pass | - | 1 |
| R turns a contactor coil that was picked by clicking its body (21293-r-turns-a-coil-picked-by-clicking-it) | Schematic | 1366x768 | pass | - | 1 |
| R turns a contactor coil that was picked by clicking its body (1920) (21294-r-turns-a-coil-picked-by-clicking-it-1920) | Schematic | 1920x1080 | pass | - | 1 |
| Page properties shows why a page number with a dot is refused, as you type (21591-page-number-dot-reason-in-the-form) | Schematic | 1366x768 | pass | - | 1 |
| Page properties shows why a page number with a dot is refused, as you type (1920) (21592-page-number-dot-reason-in-the-form-1920) | Schematic | 1920x1080 | pass | - | 1 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Assistant | 1366x600 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/17-ask-claude-agree-gate-1366x600-03-finding-1.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `17-ask-claude-agree-gate` at 1366x600. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text ask claude`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `expect "Scroll down and read"`
10. `expect_disabled "I have read this and agree"`
11. `expect_disabled "Turn Claude on"`
12. `shot ask-claude-agree-gate-off`
13. `scroll 1200 300 -3000`
14. `wait 6`
15. `expect "4. Agree"`
16. `expect_enabled "I have read this and agree"`
17. `shot ask-claude-agree-gate-on`
18. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cables' over 'Expand'

![F-001](shots/17-ask-claude-agree-gate-1366x600-03-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
