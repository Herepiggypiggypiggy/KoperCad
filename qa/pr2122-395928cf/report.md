# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 8 run(s): 8 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/ctarget/debug/kopercad`, built 1796145028 (unix time), source at git 395928cf7b.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Bridging terminals 4 and 6 over 5 is refused with the reason (21221-bridge-over-terminal-refused) | Terminals | 1366x768 | pass | - | 3 |
| Terminal-strips lesson bridges the neighbouring 0 V terminals 5 and 6 (21222-lesson-bridge-5-and-6) | Learn | 1366x768 | pass | - | 3 |
| Terminal-strips lesson bridges the neighbouring 0 V terminals 5 and 6 (21222-lesson-bridge-5-and-6) | Learn | 1920x1080 | pass | - | 3 |
| Bridging terminals 4 and 6 over 5 is refused with the reason, 1920 (21223-bridge-over-terminal-refused-1920) | Terminals | 1920x1080 | pass | - | 3 |
| A jumper between neighbouring terminals draws its bridge bar (2470-jumper-bar-across-skip) | Terminals | 1366x768 | pass | - | 2 |
| A jumper between neighbouring terminals draws its bridge bar (1920x1080) (2471-jumper-bar-across-skip-1920) | Terminals | 1920x1080 | pass | - | 2 |
| Terminal rows: Draw no longer lists them, the terminal right-click menu does (7374-terminal-right-click) | Terminals | 1366x768 | pass | F-001 | 5 |
| Terminal rows: Draw no longer lists them, the terminal right-click menu does (7375-terminal-right-click-1920) | Terminals | 1920x1080 | pass | - | 4 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Terminals | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7374-terminal-right-click-1366x768-03-finding-1.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7374-terminal-right-click` at 1366x768. Kind: layout-maybe.

Steps:

1. `key ctrl+k`
2. `wait 4`
3. `text terminal strips`
4. `wait 6`
5. `key Enter`
6. `wait 40`
7. `shot 01-lesson-start`
8. `try click_text "Next"`
9. `wait 20`
10. `try click_text "Do it for me"`
11. `wait 30`
12. `try click_text "Do it for me"`
13. `wait 30`
14. `try click_text "Do it for me"`
15. `wait 30`
16. `try click_text "Do it for me"`
17. `wait 30`
18. `try click_text "Next"`
19. `wait 20`
20. `try click_text "Do it for me"`
21. `wait 30`
22. `expect "2 selected"`
23. `click 617 338 right`
24. `wait 10`
25. `shot 02-terminal-right-click-menu`
26. `expect "Connect terminals"`
27. `expect "Disconnect terminals"`
28. `expect "Strip number"`
29. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Renumber terminals' over 'Save as macro'

![F-001](shots/7374-terminal-right-click-1366x768-03-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
