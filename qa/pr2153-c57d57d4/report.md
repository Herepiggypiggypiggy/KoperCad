# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 6 run(s): 6 passed, 0 failed; 2 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/ctarget/debug/kopercad`, built 1796164904 (unix time), source at git c57d57d4a2.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Ctrl+D refuses a copy that would leave the sheet, with the reason (21251-ctrl-d-stays-on-the-sheet) | Schematic | 1366x768 | pass | - | 1 |
| Ctrl+D refuses a copy that would leave the sheet, with the reason, 1920 (21252-ctrl-d-stays-on-the-sheet-1920) | Schematic | 1920x1080 | pass | - | 1 |
| Rename terminals refuses a name with a space, with the reason (21253-rename-terminals-refuses-bad-names) | Windows | 1366x768 | pass | F-001 | 2 |
| Rename terminals refuses a name with a space, with the reason, 1920 (21254-rename-terminals-refuses-bad-names-1920) | Windows | 1920x1080 | pass | F-002 | 2 |
| A wire drag released on the status bar is dropped, not left rubber-banding (21257-wire-drag-released-off-the-canvas-ends) | Schematic | 1366x768 | pass | - | 1 |
| A wire drag released on the status bar is dropped, not left rubber-banding, 1920 (21258-wire-drag-released-off-the-canvas-ends-1920) | Schematic | 1920x1080 | pass | - | 1 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Windows | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/21253-rename-terminals-refuses-bad-names-1366x768-02-finding-1.png |
| F-002 | S4 | Windows | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/21254-rename-terminals-refuses-bad-names-1920-1920x1080-02-finding-2.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `21253-rename-terminals-refuses-bad-names` at 1366x768. Kind: layout-maybe.

Steps:

1. `key ctrl+k`
2. `wait 4`
3. `text terminal strips`
4. `wait 6`
5. `key Enter`
6. `wait 40`
7. `try click_text "Next"`
8. `wait 20`
9. `try click_text "Do it for me"`
10. `wait 30`
11. `try click_text "Do it for me"`
12. `wait 30`
13. `try click_text "Do it for me"`
14. `wait 30`
15. `try click_text "Do it for me"`
16. `wait 30`
17. `try click_text "Next"`
18. `wait 20`
19. `try click_text "Do it for me"`
20. `wait 30`
21. `key ctrl+k`
22. `wait 4`
23. `text rename terminals`
24. `wait 8`
25. `key Enter`
26. `wait 30`
27. `click 1192 360`
28. `text 2`
29. `click 1192 402`
30. `text A B`
31. `wait 10`
32. `expect "A name cannot hold a space"`
33. `shot space`
34. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: ' Restart lesson' over 'Error: 2  ->  A B: A name cannot hold a ...'

![F-001](shots/21253-rename-terminals-refuses-bad-names-1366x768-02-finding-1.png)

### F-002 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `21254-rename-terminals-refuses-bad-names-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `key ctrl+k`
2. `wait 4`
3. `text terminal strips`
4. `wait 6`
5. `key Enter`
6. `wait 40`
7. `try click_text "Next"`
8. `wait 20`
9. `try click_text "Do it for me"`
10. `wait 30`
11. `try click_text "Do it for me"`
12. `wait 30`
13. `try click_text "Do it for me"`
14. `wait 30`
15. `try click_text "Do it for me"`
16. `wait 30`
17. `try click_text "Next"`
18. `wait 20`
19. `try click_text "Do it for me"`
20. `wait 30`
21. `key ctrl+k`
22. `wait 4`
23. `text rename terminals`
24. `wait 8`
25. `key Enter`
26. `wait 30`
27. `click 1745 469`
28. `text 2`
29. `click 1745 511`
30. `text A B`
31. `wait 10`
32. `expect "A name cannot hold a space"`
33. `shot space`
34. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: ' Restart lesson' over ''

![F-002](shots/21254-rename-terminals-refuses-bad-names-1920-1920x1080-02-finding-2.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
