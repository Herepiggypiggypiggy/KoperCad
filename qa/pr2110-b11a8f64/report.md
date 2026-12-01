# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 8 run(s): 8 passed, 0 failed; 2 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796133131 (unix time), source at git 9b9a2bb365.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Cabinet Routes panel: warnings are count chips with a fix button (9510-routes-count-chips) | Cabinet | 1366x768 | pass | - | 2 |
| Cabinet Routes panel: warnings are count chips with a fix button (9510-routes-count-chips) | Cabinet | 1920x1080 | pass | - | 2 |
| 3D shell and door follow the chosen enclosure (spec a, synthetic) (95101-3d-shell-spec-a) | Cabinet | 1366x768 | pass | - | 3 |
| 3D shell and door follow the chosen enclosure (spec a, synthetic) (95101b-3d-shell-spec-a-1920) | Cabinet | 1920x1080 | pass | - | 3 |
| 3D shell and door follow the chosen enclosure (spec b, synthetic) (95102-3d-shell-spec-b) | Cabinet | 1366x768 | pass | - | 3 |
| 3D shell and door follow the chosen enclosure (spec b, synthetic) (95102b-3d-shell-spec-b-1920) | Cabinet | 1920x1080 | pass | - | 3 |
| EMC findings are triangles on the drawing, with a popover and a fix preview (1366x768) (9511-emc-triangles-popover-1366x768) | Check | 1366x768 | pass | F-001 | 4 |
| EMC findings are triangles on the drawing, with a popover and a fix preview (1920x1080) (9512-emc-triangles-popover-1920x1080) | Check | 1920x1080 | pass | F-002 | 4 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Check | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9511-emc-triangles-popover-1366x768-1366x768-04-finding-1.png |
| F-002 | S4 | Check | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9512-emc-triangles-popover-1920x1080-1920x1080-04-finding-2.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9511-emc-triangles-popover-1366x768` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet.novo`
2. `wait 20`
3. `key ctrl+k`
4. `text EMC check`
5. `key enter`
6. `wait 10`
7. `click_text "Run the EMC rules with the design checks"`
8. `wait 10`
9. `key Escape`
10. `wait 10`
11. `shot emc-triangles`
12. `check_layout`
13. `click 191 158`
14. `wait 6`
15. `click_text "›"`
16. `wait 6`
17. `click_text "›"`
18. `wait 6`
19. `click_text "›"`
20. `wait 6`
21. `expect "Open EMC check"`
22. `expect "Sensitive device near drive"`
23. `expect "Preview the fix"`
24. `shot emc-popover`
25. `check_layout`
26. `click_text "Preview the fix" Button`
27. `wait 12`
28. `expect "EMC check"`
29. `expect "Preview"`
30. `shot emc-fix-preview`
31. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cabinet' over 'Close window'

![F-001](shots/9511-emc-triangles-popover-1366x768-1366x768-04-finding-1.png)

### F-002 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `9512-emc-triangles-popover-1920x1080` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/emc-cabinet.novo`
2. `wait 20`
3. `key ctrl+k`
4. `text EMC check`
5. `key enter`
6. `wait 10`
7. `click_text "Run the EMC rules with the design checks"`
8. `wait 10`
9. `key Escape`
10. `wait 10`
11. `shot emc-triangles`
12. `check_layout`
13. `click 468 256`
14. `wait 6`
15. `click_text "›"`
16. `wait 6`
17. `click_text "›"`
18. `wait 6`
19. `click_text "›"`
20. `wait 6`
21. `expect "Open EMC check"`
22. `expect "Sensitive device near drive"`
23. `expect "Preview the fix"`
24. `shot emc-popover`
25. `check_layout`
26. `click_text "Preview the fix" Button`
27. `wait 12`
28. `expect "EMC check"`
29. `expect "Preview"`
30. `shot emc-fix-preview`
31. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: ' New' over 'Run the EMC rules with the design checks'; '' over 'Save EMC record (Excel)'

![F-002](shots/9512-emc-triangles-popover-1920x1080-1920x1080-04-finding-2.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
