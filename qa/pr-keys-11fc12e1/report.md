# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 9 run(s): 9 passed, 0 failed; 3 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796204823 (unix time), source at git 11fc12e1d5.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Ctrl+Enter sends the question in Ask Claude (20916-ask-claude-ctrl-enter-sends) | Assistant | 1366x768 | pass | - | 2 |
| Ctrl+7 opens Commissioning from the Cabinet and from the 3D view (20917-commissioning-key-from-cabinet-and-3d) | Shell | 1366x768 | pass | - | 3 |
| Ctrl+7 opens Commissioning from the Cabinet and from the 3D view (20917-commissioning-key-from-cabinet-and-3d) | Shell | 1920x1080 | pass | - | 3 |
| Ask Claude suggests a wire number and Apply changes it (10-ask-claude-wire-number) | Assistant | 1366x768 | pass | - | 3 |
| Ask Claude is off by default and says so (09-ask-claude) | Assistant | 1366x768 | pass | - | 4 |
| Ask Claude is off by default and says so (09-ask-claude) | Assistant | 1920x1080 | pass | - | 4 |
| Ask Claude is off by default and says so (09-ask-claude) | Assistant | 1366x600 | pass | F-001, F-002, F-003 | 7 |
| Recovering a damaged project can be found (37-recover-discoverable) | Start | 1366x768 | pass | - | 5 |
| Recovering a damaged project can be found (37-recover-discoverable) | Start | 1920x1080 | pass | - | 5 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Assistant | 1366x600 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/09-ask-claude-1366x600-02-finding-1.png |
| F-002 | S4 | Assistant | 1366x600 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/09-ask-claude-1366x600-05-finding-2.png |
| F-003 | S4 | Assistant | 1366x600 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/09-ask-claude-1366x600-07-finding-3.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `09-ask-claude` at 1366x600. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text ask claude`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `expect "Claude is off"`
10. `expect "nothing is sent"`
11. `expect "Uses your own Anthropic API key"`
12. `expect "1. Your API key"`
13. `expect "No key yet"`
14. `expect "2. What Claude may read"`
15. `expect "3. Model and budget"`
16. `expect "4. Agree"`
17. `shot ask-claude-settings`
18. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cables' over 'Expand'

![F-001](shots/09-ask-claude-1366x600-02-finding-1.png)

### F-002 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `09-ask-claude` at 1366x600. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text ask claude`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `expect "Claude is off"`
10. `expect "nothing is sent"`
11. `expect "Uses your own Anthropic API key"`
12. `expect "1. Your API key"`
13. `expect "No key yet"`
14. `expect "2. What Claude may read"`
15. `expect "3. Model and budget"`
16. `expect "4. Agree"`
17. `shot ask-claude-settings`
18. `check_layout`
19. `check_blank ask-claude-settings`
20. `scroll 250 300 -3000`
21. `wait 4`
22. `expect "Monthly limit"`
23. `expect "Claude can suggest changes"`
24. `shot ask-claude-settings-end`
25. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cables' over 'Expand'

![F-002](shots/09-ask-claude-1366x600-05-finding-2.png)

### F-003 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `09-ask-claude` at 1366x600. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text ask claude`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `expect "Claude is off"`
10. `expect "nothing is sent"`
11. `expect "Uses your own Anthropic API key"`
12. `expect "1. Your API key"`
13. `expect "No key yet"`
14. `expect "2. What Claude may read"`
15. `expect "3. Model and budget"`
16. `expect "4. Agree"`
17. `shot ask-claude-settings`
18. `check_layout`
19. `check_blank ask-claude-settings`
20. `scroll 250 300 -3000`
21. `wait 4`
22. `expect "Monthly limit"`
23. `expect "Claude can suggest changes"`
24. `shot ask-claude-settings-end`
25. `check_layout`
26. `scroll 250 300 3000`
27. `wait 4`
28. `click_text "Hide settings" Button`
29. `wait 6`
30. `expect "Turn Claude on above"`
31. `shot ask-claude-closed`
32. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cables' over 'Expand'

![F-003](shots/09-ask-claude-1366x600-07-finding-3.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
