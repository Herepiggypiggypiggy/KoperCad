# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 1 run(s): 0 passed, 1 failed; 2 finding(s) (2 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796101453 (unix time), source at git 1626a01988.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Terminal rows: Draw no longer lists them, the terminal right-click menu does (7374-terminal-right-click) | Terminals | 1366x768 | fail | F-001, F-002 | 6 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Terminals | 1366x768 | `Disconnect terminals` not on screen | shots/7374-terminal-right-click-1366x768-03-finding-1.png |
| F-002 | S3 | Terminals | 1366x768 | `Strip number` not on screen | shots/7374-terminal-right-click-1366x768-04-finding-2.png |

### F-001 S3 `Disconnect terminals` not on screen

Scenario `7374-terminal-right-click` at 1366x768. Kind: expect.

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
23. `click 553 414 right`
24. `wait 10`
25. `shot 02-terminal-right-click-menu`
26. `expect "Connect terminals"`
27. `expect "Disconnect terminals"`

- Expected: a control or text containing `Disconnect terminals`
- Saw: not found in the widget tree

![F-001](shots/7374-terminal-right-click-1366x768-03-finding-1.png)

### F-002 S3 `Strip number` not on screen

Scenario `7374-terminal-right-click` at 1366x768. Kind: expect.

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
23. `click 553 414 right`
24. `wait 10`
25. `shot 02-terminal-right-click-menu`
26. `expect "Connect terminals"`
27. `expect "Disconnect terminals"`
28. `expect "Strip number"`

- Expected: a control or text containing `Strip number`
- Saw: not found in the widget tree

![F-002](shots/7374-terminal-right-click-1366x768-04-finding-2.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
