# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target/debug/kopercad`, built 1796073512 (unix time), source at git 152c408934.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Rename terminals: both fields are on screen and the form is not clipped (2835-rename-terminals-both-fields) | Windows | 1366x768 | pass | - | 1 |
| Rename terminals: both fields are on screen and the form is not clipped (2835-rename-terminals-both-fields) | Windows | 1920x1080 | pass | F-001 | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Windows | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/2835-rename-terminals-both-fields-1920x1080-02-finding-1.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `2835-rename-terminals-both-fields` at 1920x1080. Kind: layout-maybe.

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
27. `expect "Nothing matches yet"`
28. `expect "Replace with"`
29. `shot rename-fields`
30. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: ' Restart lesson' over ''

![F-001](shots/2835-rename-terminals-both-fields-1920x1080-02-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
