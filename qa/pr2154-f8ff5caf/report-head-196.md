# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 12 run(s): 12 passed, 0 failed; 2 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796165080 (unix time), source at git f8ff5caf53.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Work cards: wiring openings and a filter fan become cut-out cards (196-workpack-wiring-opening-cards) | 3D | 1366x768 | pass | - | 2 |
| Work cards: wiring openings and a filter fan become cut-out cards (196-workpack-wiring-opening-cards) | 3D | 1920x1080 | pass | - | 2 |
| New cabinet: the maker's STEP file for the picked enclosure matches, sizes become STEP values (1960-new-cabinet-step-matches) | Cabinet | 1366x768 | pass | - | 3 |
| New cabinet: the maker's STEP file for the picked enclosure matches, sizes become STEP values (1960-new-cabinet-step-matches) | Cabinet | 1920x1080 | pass | - | 3 |
| New cabinet: a STEP file of another article shows both numbers and the file's size wins (1961-new-cabinet-step-differs) | Cabinet | 1366x768 | pass | - | 1 |
| New cabinet: a STEP file of another article shows both numbers and the file's size wins (1961-new-cabinet-step-differs) | Cabinet | 1920x1080 | pass | - | 1 |
| New cabinet: a STEP file alone makes the enclosure, and a file that is not a STEP is refused in words (1962-new-cabinet-step-alone) | Cabinet | 1366x768 | pass | - | 3 |
| New cabinet: a STEP file alone makes the enclosure, and a file that is not a STEP is refused in words (1962-new-cabinet-step-alone) | Cabinet | 1920x1080 | pass | - | 3 |
| 3D Heat: Shell setup in Vents and fans, model words visible without hovering (19690-3d-heat-shell-setup) | 3D | 1366x768 | pass | - | 2 |
| 3D Heat: Shell setup in Vents and fans, model words visible without hovering (19690-3d-heat-shell-setup) | 3D | 1920x1080 | pass | - | 2 |
| 3D Heat: Cabinet shell block after a run shows the heat split and face temperatures as model (19691-3d-heat-shell-result) | 3D | 1366x768 | pass | F-001 | 3 |
| 3D Heat (1920x1080): Cabinet shell block after a run shows the heat split and face temperatures as model (19691b-3d-heat-shell-result-1920) | 3D | 1920x1080 | pass | F-002 | 3 |

## Files kept

Exports the run wrote, copied next to this report:

- `files/196-workpack-wiring-opening-cards-1366x768-qa_196_work_cards.pdf`
- `files/196-workpack-wiring-opening-cards-1920x1080-qa_196_work_cards.pdf`

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | 3D | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/19691-3d-heat-shell-result-1366x768-02-finding-1.png |
| F-002 | S4 | 3D | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/19691b-3d-heat-shell-result-1920-1920x1080-02-finding-2.png |

### F-001 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `19691-3d-heat-shell-result` at 1366x768. Kind: layout-maybe.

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
11. `try click_text Cancel`
12. `wait 30`
13. `click_text "Settings for the next run"`
14. `wait 10`
15. `click_text Quick`
16. `wait 10`
17. `click_text Simulate #2`
18. `wait_s 120`
19. `scroll 870 560 -400`
20. `wait 20`
21. `click_text "Cabinet shell"`
22. `wait 20`
23. `scroll 870 560 -600`
24. `wait 20`
25. `expect "Through the shell"`
26. `expect "model"`
27. `shot shell-result`
28. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Reports' over 'F2'; 'Hide' over 'Wire heat in the ducts'


### F-002 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `19691b-3d-heat-shell-result-1920` at 1920x1080. Kind: layout-maybe.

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
11. `try click_text Cancel`
12. `wait 30`
13. `click_text "Settings for the next run"`
14. `wait 10`
15. `click_text Quick`
16. `wait 10`
17. `click_text Simulate #2`
18. `wait_s 120`
19. `scroll 1420 560 -400`
20. `wait 20`
21. `click_text "Cabinet shell"`
22. `wait 20`
23. `scroll 1420 560 -600`
24. `wait 20`
25. `expect "Through the shell"`
26. `expect "model"`
27. `shot shell-result`
28. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Devices' over 'F2'


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
