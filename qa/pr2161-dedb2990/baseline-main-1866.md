# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 0 passed, 2 failed; 4 finding(s) (4 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796170165 (unix time), source at git 1f45c43c32.

App: 1920.0x1080.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| 3D Heat: pinned probes, plot along a line and air volume numbers (1866-heat-probes-line-numbers-1920) | 3D | 1920x1080 | fail | F-001, F-002 | 5 |
| 3D Heat: pinned probes, plot along a line and air volume numbers (1866-heat-probes-line-numbers) | 3D | 1366x768 | fail | F-003, F-004 | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | 3D | 1920x1080 | `Copy as CSV` not on screen | shots/1866-heat-probes-line-numbers-1920-1920x1080-02-finding-1.png |
| F-002 | S3 | 3D | 1920x1080 | `Along` not on screen | shots/1866-heat-probes-line-numbers-1920-1920x1080-03-finding-2.png |
| F-003 | S3 | 3D | 1366x768 | `Probe:` not on screen | shots/1866-heat-probes-line-numbers-1366x768-01-finding-3.png |
| F-004 | S3 | 3D | 1366x768 | step failed: click_text Pin | shots/1866-heat-probes-line-numbers-1366x768-02-finding-4.png |

### F-001 S3 `Copy as CSV` not on screen

Scenario `1866-heat-probes-line-numbers-1920` at 1920x1080. Kind: expect.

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
21. `wait_s 200`
22. `click_text Probe`
23. `wait 10`
24. `click 900 520`
25. `wait 10`
26. `expect "Probe:"`
27. `click_text Pin`
28. `wait 10`
29. `shot pinned`
30. `click_text Line`
31. `wait 10`
32. `click 880 480`
33. `click 1050 720`
34. `wait 20`
35. `expect "Copy as CSV"`

- Expected: a control or text containing `Copy as CSV`
- Saw: not found in the widget tree


### F-002 S3 `Along` not on screen

Scenario `1866-heat-probes-line-numbers-1920` at 1920x1080. Kind: expect.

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
21. `wait_s 200`
22. `click_text Probe`
23. `wait 10`
24. `click 900 520`
25. `wait 10`
26. `expect "Probe:"`
27. `click_text Pin`
28. `wait 10`
29. `shot pinned`
30. `click_text Line`
31. `wait 10`
32. `click 880 480`
33. `click 1050 720`
34. `wait 20`
35. `expect "Copy as CSV"`
36. `expect "Along"`

- Expected: a control or text containing `Along`
- Saw: not found in the widget tree


### F-003 S3 `Probe:` not on screen

Scenario `1866-heat-probes-line-numbers` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait_s 5`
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
19. `wait_s 3`
20. `click_text Simulate #2`
21. `wait_s 200`
22. `try click 462 146`
23. `wait 10`
24. `click_text Probe`
25. `wait 10`
26. `click 850 450`
27. `wait 10`
28. `expect "Probe:"`

- Expected: a control or text containing `Probe:`
- Saw: not found in the widget tree


### F-004 S3 step failed: click_text Pin

Scenario `1866-heat-probes-line-numbers` at 1366x768. Kind: step.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `click_text Cancel`
8. `wait_s 5`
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
19. `wait_s 3`
20. `click_text Simulate #2`
21. `wait_s 200`
22. `try click 462 146`
23. `wait 10`
24. `click_text Probe`
25. `wait 10`
26. `click 850 450`
27. `wait 10`
28. `expect "Probe:"`
29. `click_text Pin`

- Expected: the step runs
- Saw: no enabled widget labelled `Pin` (match 1)


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
