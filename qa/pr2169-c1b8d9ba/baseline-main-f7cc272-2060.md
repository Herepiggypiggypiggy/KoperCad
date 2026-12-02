# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 0 passed, 2 failed; 2 finding(s) (2 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796179205 (unix time), source at git f7cc2729e8.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| 3D Heat: the change B - A says when A and B ran at different levels (2060-heat-delta-says-levels-differ) | 3D | 1366x768 | fail | F-001 | 2 |
| 3D Heat: the change B - A says when A and B ran at different levels (2060-heat-delta-says-levels-differ) | 3D | 1920x1080 | fail | F-002 | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | 3D | 1366x768 | `not your edit` not on screen | shots/2060-heat-delta-says-levels-differ-1366x768-02-finding-1.png |
| F-002 | S3 | 3D | 1920x1080 | `not your edit` not on screen | shots/2060-heat-delta-says-levels-differ-1920x1080-02-finding-2.png |

### F-001 S3 `not your edit` not on screen

Scenario `2060-heat-delta-says-levels-differ` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait 10`
9. `click_text Auto #1`
10. `wait 10`
11. `wait 30`
12. `try click_text Cancel`
13. `wait 30`
14. `try click_text Cancel`
15. `wait 20`
16. `click_text "Settings for the next run"`
17. `wait 10`
18. `click_text Quick`
19. `wait 10`
20. `click_text Simulate #2`
21. `wait_s 60`
22. `click_text "Keep as A"`
23. `wait 10`
24. `click_text Balanced`
25. `wait 10`
26. `click_text Simulate #2`
27. `wait_s 90`
28. `try click_text Cancel`
29. `wait 20`
30. `click_text "Δ B − A"`
31. `wait 20`
32. `click_text Cabinet #1`
33. `wait 30`
34. `shot delta`
35. `expect "Change B − A"`
36. `expect "not your edit"`

- Expected: a control or text containing `not your edit`
- Saw: not found in the widget tree


### F-002 S3 `not your edit` not on screen

Scenario `2060-heat-delta-says-levels-differ` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait 10`
9. `click_text Auto #1`
10. `wait 10`
11. `wait 30`
12. `try click_text Cancel`
13. `wait 30`
14. `try click_text Cancel`
15. `wait 20`
16. `click_text "Settings for the next run"`
17. `wait 10`
18. `click_text Quick`
19. `wait 10`
20. `click_text Simulate #2`
21. `wait_s 60`
22. `click_text "Keep as A"`
23. `wait 10`
24. `click_text Balanced`
25. `wait 10`
26. `click_text Simulate #2`
27. `wait_s 90`
28. `try click_text Cancel`
29. `wait 20`
30. `click_text "Δ B − A"`
31. `wait 20`
32. `click_text Cabinet #1`
33. `wait 30`
34. `shot delta`
35. `expect "Change B − A"`
36. `expect "not your edit"`

- Expected: a control or text containing `not your edit`
- Saw: not found in the widget tree


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
