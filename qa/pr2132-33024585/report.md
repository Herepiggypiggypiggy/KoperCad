# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 8 run(s): 8 passed, 0 failed; 2 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target/debug/kopercad`, built 1796149077 (unix time), source at git 3302458566.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Preferences: the four cross-reference choices fit inside the window (20181-preferences-hidden-segment-fits-1366x768) | Preferences | 1366x768 | pass | F-001 | 2 |
| Show in Cabinet for a device that is not on a plate stays on the drawing (20182-show-in-cabinet-unplaced-stays-put) | Schematic | 1366x768 | pass | - | 1 |
| Show in Cabinet for a device that is not on a plate stays on the drawing (20182-show-in-cabinet-unplaced-stays-put) | Schematic | 1920x1080 | pass | - | 1 |
| Preferences: the four cross-reference choices fit inside the window (20183-preferences-hidden-segment-fits-1920x1080) | Preferences | 1920x1080 | pass | F-002 | 2 |
| Wires from one pin that part after a shared stretch show a dot where they part (20184-wires-branch-dot-where-they-part-1366x768) | Schematic | 1366x768 | pass | - | 1 |
| Wires from one pin that part after a shared stretch show a dot where they part (20185-wires-branch-dot-where-they-part-1920x1080) | Schematic | 1920x1080 | pass | - | 1 |
| A contact given its coil's tag reads Linked to as a success, not a refusal (20186-linked-to-coil-is-not-a-refusal-1366x768) | Schematic | 1366x768 | pass | - | 1 |
| A contact given its coil's tag reads Linked to as a success, not a refusal (20187-linked-to-coil-is-not-a-refusal-1920x1080) | Schematic | 1920x1080 | pass | - | 1 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Preferences | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20181-preferences-hidden-segment-fits-1366x768-1366x768-02-finding-1.png |
| F-002 | S4 | Preferences | 1920x1080 | 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20183-preferences-hidden-segment-fits-1920x1080-1920x1080-02-finding-2.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20181-preferences-hidden-segment-fits-1366x768` at 1366x768. Kind: layout-maybe.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `expect "Cross references on screen"`
10. `wait 6`
11. `scroll 1200 400 -700`
12. `wait 6`
13. `shot cross-references-row`
14. `expect "Hidden"`
15. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Help' over 'Normal'

![F-001](shots/20181-preferences-hidden-segment-fits-1366x768-1366x768-02-finding-1.png)

### F-002 S4 5 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20183-preferences-hidden-segment-fits-1920x1080` at 1920x1080. Kind: layout-maybe.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `expect "Cross references on screen"`
10. `wait 6`
11. `scroll 1750 540 -700`
12. `wait 6`
13. `shot cross-references-row`
14. `expect "Hidden"`
15. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Search or run Ctrl+K' over 'Auto'; 'Search or run Ctrl+K' over 'Always'; 'Search or run Ctrl+K' over 'Icons only'; '' over 'Shown'; 'Help' over 'Shown'

![F-002](shots/20183-preferences-hidden-segment-fits-1920x1080-1920x1080-02-finding-2.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
