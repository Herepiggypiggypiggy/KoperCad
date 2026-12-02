# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 7 run(s): 7 passed, 0 failed; 4 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796207902 (unix time), source at git 697473b245.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Autopilot groups its list by protective device and follows the project's wire rules (08-autopilot-groups) | Reports | 1366x768 | pass | F-001, F-002, F-003 | 7 |
| Autopilot groups its list by protective device and follows the project's wire rules (08-autopilot-groups) | Reports | 1920x1080 | pass | - | 4 |
| A wire that breaks the project's house wire rules is listed in Issues (08-autopilot-issues) | Reports | 1366x768 | pass | - | 5 |
| A neutral wire that is not blue is listed in Issues under IEC 60204-1 (08-autopilot-neutral) | Reports | 1366x768 | pass | - | 4 |
| A neutral wire that is not blue is listed in Issues under IEC 60204-1 (08-autopilot-neutral) | Reports | 1920x1080 | pass | - | 4 |
| Autopilot fills in the example, Ready to build meter (08-autopilot) | Reports | 1366x768 | pass | F-004 | 5 |
| Autopilot fills in the example, Ready to build meter (08-autopilot) | Reports | 1920x1080 | pass | - | 4 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Reports | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/08-autopilot-groups-1366x768-03-finding-1.png |
| F-002 | S4 | Reports | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/08-autopilot-groups-1366x768-05-finding-2.png |
| F-003 | S4 | Reports | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/08-autopilot-groups-1366x768-07-finding-3.png |
| F-004 | S4 | Reports | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/08-autopilot-1366x768-04-finding-4.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `08-autopilot-groups` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text Reports`
4. `wait 5`
5. `click_text "Bench output..."`
6. `wait 20`
7. `click_text Autopilot`
8. `wait 20`
9. `expect "Accept all"`
10. `expect "Wire rules: IEC 60204-1"`
11. `expect "changes"`
12. `shot autopilot-groups-closed`
13. `check_blank autopilot-groups-closed`
14. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Warning: Wire size or colour not set' over ''

![F-001](shots/08-autopilot-groups-1366x768-03-finding-1.png)

### F-002 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `08-autopilot-groups` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text Reports`
4. `wait 5`
5. `click_text "Bench output..."`
6. `wait 20`
7. `click_text Autopilot`
8. `wait 20`
9. `expect "Accept all"`
10. `expect "Wire rules: IEC 60204-1"`
11. `expect "changes"`
12. `shot autopilot-groups-closed`
13. `check_blank autopilot-groups-closed`
14. `check_layout`
15. `click_text "Wire rules: IEC 60204-1"`
16. `wait 5`
17. `click_text "House rules"`
18. `wait 10`
19. `expect "Wire rules: House rules"`
20. `expect "AC control"`
21. `expect "Smallest control wire"`
22. `shot autopilot-wire-rules`
23. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Warning: Wire size or colour not set' over ''; 'Export bench cut list (PDF)' over 'IEC 60204-1'

![F-002](shots/08-autopilot-groups-1366x768-05-finding-2.png)

### F-003 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `08-autopilot-groups` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text Reports`
4. `wait 5`
5. `click_text "Bench output..."`
6. `wait 20`
7. `click_text Autopilot`
8. `wait 20`
9. `expect "Accept all"`
10. `expect "Wire rules: IEC 60204-1"`
11. `expect "changes"`
12. `shot autopilot-groups-closed`
13. `check_blank autopilot-groups-closed`
14. `check_layout`
15. `click_text "Wire rules: IEC 60204-1"`
16. `wait 5`
17. `click_text "House rules"`
18. `wait 10`
19. `expect "Wire rules: House rules"`
20. `expect "AC control"`
21. `expect "Smallest control wire"`
22. `shot autopilot-wire-rules`
23. `check_layout`
24. `click_text "Wire rules: House rules"`
25. `wait 5`
26. `try scroll 1200 600 -600`
27. `try scroll 1750 600 -600`
28. `wait 4`
29. `click_text "14 changes"`
30. `wait 5`
31. `expect "Accept ticked in this group"`
32. `shot autopilot-group-open`
33. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Warning: Wire size or colour not set' over ''

![F-003](shots/08-autopilot-groups-1366x768-07-finding-3.png)

### F-004 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `08-autopilot` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text Reports`
4. `wait 5`
5. `click_text "Bench output..."`
6. `wait 20`
7. `expect "Wires ready to build"`
8. `expect "Before you print"`
9. `expect "Wires without size"`
10. `shot bench-before`
11. `check_layout`
12. `click_text Autopilot`
13. `wait 20`
14. `expect "Accept all"`
15. `expect "planning value"`
16. `shot autopilot-review`
17. `check_blank autopilot-review`
18. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Warning: Wire size or colour not set' over ''

![F-004](shots/08-autopilot-1366x768-04-finding-4.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
