# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 3 run(s): 0 passed, 3 failed; 8 finding(s) (8 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796205060 (unix time), source at git 11fc12e1d5.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Ctrl+Enter sends the question in Ask Claude (20916-ask-claude-ctrl-enter-sends) | Assistant | 1366x768 | fail | F-001, F-002, F-003, F-004 | 6 |
| Ctrl+7 opens Commissioning from the Cabinet and from the 3D view (20917-commissioning-key-from-cabinet-and-3d) | Shell | 1366x768 | fail | F-005, F-006 | 5 |
| Ctrl+7 opens Commissioning from the Cabinet and from the 3D view (20917-commissioning-key-from-cabinet-and-3d) | Shell | 1920x1080 | fail | F-007, F-008 | 5 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Assistant | 1366x768 | `Suggested change` not on screen | shots/20916-ask-claude-ctrl-enter-sends-1366x768-02-finding-1.png |
| F-002 | S3 | Assistant | 1366x768 | `Number the wire from` not on screen | shots/20916-ask-claude-ctrl-enter-sends-1366x768-03-finding-2.png |
| F-003 | S3 | Assistant | 1366x768 | `and its net L1-77` not on screen | shots/20916-ask-claude-ctrl-enter-sends-1366x768-04-finding-3.png |
| F-004 | S3 | Assistant | 1366x768 | `Replaces the current number of the wire from` not on screen | shots/20916-ask-claude-ctrl-enter-sends-1366x768-05-finding-4.png |
| F-005 | S3 | Shell | 1366x768 | `Redlines` not on screen | shots/20917-commissioning-key-from-cabinet-and-3d-1366x768-02-finding-5.png |
| F-006 | S3 | Shell | 1366x768 | `Redlines` not on screen | shots/20917-commissioning-key-from-cabinet-and-3d-1366x768-04-finding-6.png |
| F-007 | S3 | Shell | 1920x1080 | `Redlines` not on screen | shots/20917-commissioning-key-from-cabinet-and-3d-1920x1080-02-finding-7.png |
| F-008 | S3 | Shell | 1920x1080 | `Redlines` not on screen | shots/20917-commissioning-key-from-cabinet-and-3d-1920x1080-04-finding-8.png |

### F-001 S3 `Suggested change` not on screen

Scenario `20916-ask-claude-ctrl-enter-sends` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text ask claude`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `expect "Test replay"`
10. `scroll 1200 300 -300`
11. `wait 4`
12. `click_text "Whole project"`
13. `wait 4`
14. `scroll 1200 300 -3000`
15. `wait 4`
16. `click_text "I have read this and agree"`
17. `wait 4`
18. `click_text "Turn Claude on" Button`
19. `wait 8`
20. `expect "Claude is on"`
21. `shot ask-claude-on`
22. `check_layout`
23. `click_text "" MultilineTextInput`
24. `wait 3`
25. `text Fix my wire numbers`
26. `key ctrl+Enter`
27. `wait 60`
28. `expect "Suggested change"`

- Expected: a control or text containing `Suggested change`
- Saw: not found in the widget tree

![F-001](shots/20916-ask-claude-ctrl-enter-sends-1366x768-02-finding-1.png)

### F-002 S3 `Number the wire from` not on screen

Scenario `20916-ask-claude-ctrl-enter-sends` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text ask claude`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `expect "Test replay"`
10. `scroll 1200 300 -300`
11. `wait 4`
12. `click_text "Whole project"`
13. `wait 4`
14. `scroll 1200 300 -3000`
15. `wait 4`
16. `click_text "I have read this and agree"`
17. `wait 4`
18. `click_text "Turn Claude on" Button`
19. `wait 8`
20. `expect "Claude is on"`
21. `shot ask-claude-on`
22. `check_layout`
23. `click_text "" MultilineTextInput`
24. `wait 3`
25. `text Fix my wire numbers`
26. `key ctrl+Enter`
27. `wait 60`
28. `expect "Suggested change"`
29. `expect "Number the wire from"`

- Expected: a control or text containing `Number the wire from`
- Saw: not found in the widget tree

![F-002](shots/20916-ask-claude-ctrl-enter-sends-1366x768-03-finding-2.png)

### F-003 S3 `and its net L1-77` not on screen

Scenario `20916-ask-claude-ctrl-enter-sends` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text ask claude`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `expect "Test replay"`
10. `scroll 1200 300 -300`
11. `wait 4`
12. `click_text "Whole project"`
13. `wait 4`
14. `scroll 1200 300 -3000`
15. `wait 4`
16. `click_text "I have read this and agree"`
17. `wait 4`
18. `click_text "Turn Claude on" Button`
19. `wait 8`
20. `expect "Claude is on"`
21. `shot ask-claude-on`
22. `check_layout`
23. `click_text "" MultilineTextInput`
24. `wait 3`
25. `text Fix my wire numbers`
26. `key ctrl+Enter`
27. `wait 60`
28. `expect "Suggested change"`
29. `expect "Number the wire from"`
30. `expect "and its net L1-77"`

- Expected: a control or text containing `and its net L1-77`
- Saw: not found in the widget tree

![F-003](shots/20916-ask-claude-ctrl-enter-sends-1366x768-04-finding-3.png)

### F-004 S3 `Replaces the current number of the wire from` not on screen

Scenario `20916-ask-claude-ctrl-enter-sends` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text ask claude`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `expect "Test replay"`
10. `scroll 1200 300 -300`
11. `wait 4`
12. `click_text "Whole project"`
13. `wait 4`
14. `scroll 1200 300 -3000`
15. `wait 4`
16. `click_text "I have read this and agree"`
17. `wait 4`
18. `click_text "Turn Claude on" Button`
19. `wait 8`
20. `expect "Claude is on"`
21. `shot ask-claude-on`
22. `check_layout`
23. `click_text "" MultilineTextInput`
24. `wait 3`
25. `text Fix my wire numbers`
26. `key ctrl+Enter`
27. `wait 60`
28. `expect "Suggested change"`
29. `expect "Number the wire from"`
30. `expect "and its net L1-77"`
31. `expect "Replaces the current number of the wire from"`

- Expected: a control or text containing `Replaces the current number of the wire from`
- Saw: not found in the widget tree

![F-004](shots/20916-ask-claude-ctrl-enter-sends-1366x768-05-finding-4.png)

### F-005 S3 `Redlines` not on screen

Scenario `20917-commissioning-key-from-cabinet-and-3d` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `key ctrl+2`
4. `wait 30`
5. `shot cabinet`
6. `key ctrl+7`
7. `wait 30`
8. `expect "Redlines"`

- Expected: a control or text containing `Redlines`
- Saw: not found in the widget tree

![F-005](shots/20917-commissioning-key-from-cabinet-and-3d-1366x768-02-finding-5.png)

### F-006 S3 `Redlines` not on screen

Scenario `20917-commissioning-key-from-cabinet-and-3d` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `key ctrl+2`
4. `wait 30`
5. `shot cabinet`
6. `key ctrl+7`
7. `wait 30`
8. `expect "Redlines"`
9. `shot commissioning-from-cabinet`
10. `check_layout`
11. `key ctrl+6`
12. `wait 40`
13. `key ctrl+7`
14. `wait 30`
15. `expect "Redlines"`

- Expected: a control or text containing `Redlines`
- Saw: not found in the widget tree

![F-006](shots/20917-commissioning-key-from-cabinet-and-3d-1366x768-04-finding-6.png)

### F-007 S3 `Redlines` not on screen

Scenario `20917-commissioning-key-from-cabinet-and-3d` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `key ctrl+2`
4. `wait 30`
5. `shot cabinet`
6. `key ctrl+7`
7. `wait 30`
8. `expect "Redlines"`

- Expected: a control or text containing `Redlines`
- Saw: not found in the widget tree

![F-007](shots/20917-commissioning-key-from-cabinet-and-3d-1920x1080-02-finding-7.png)

### F-008 S3 `Redlines` not on screen

Scenario `20917-commissioning-key-from-cabinet-and-3d` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `key ctrl+2`
4. `wait 30`
5. `shot cabinet`
6. `key ctrl+7`
7. `wait 30`
8. `expect "Redlines"`
9. `shot commissioning-from-cabinet`
10. `check_layout`
11. `key ctrl+6`
12. `wait 40`
13. `key ctrl+7`
14. `wait 30`
15. `expect "Redlines"`

- Expected: a control or text containing `Redlines`
- Saw: not found in the widget tree

![F-008](shots/20917-commissioning-key-from-cabinet-and-3d-1920x1080-04-finding-8.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
