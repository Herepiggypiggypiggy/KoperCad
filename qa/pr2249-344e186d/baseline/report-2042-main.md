# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 1 run(s): 0 passed, 1 failed; 1 finding(s) (1 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796221303 (unix time), source at git 3bcc405e56.

App: 1920.0x1080.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| (wide) 3D Heat: Hot spots rows and a Heat-up frame word the margin the way the number reads (2042-heat-margin-words-hot-spots-and-heat-up-wide) | Heat | 1920x1080 | fail | F-001 | 4 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Heat | 1920x1080 | `over its air limit` is on screen | shots/2042-heat-margin-words-hot-spots-and-heat-up-wide-1920x1080-03-finding-1.png |

### F-001 S3 `over its air limit` is on screen

Scenario `2042-heat-margin-words-hot-spots-and-heat-up-wide` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 30`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `try click_text Cancel`
8. `wait 10`
9. `click_text Auto #1`
10. `wait 10`
11. `try click_text Cancel`
12. `wait 30`
13. `click_text "Settings for the next run"`
14. `wait 10`
15. `click_text Quick`
16. `wait 10`
17. `click_text Simulate #2`
18. `wait_s 120`
19. `click_text "Hot spots"`
20. `wait 10`
21. `expect "A1  58 °C, 3.0 W, 4 K over its air limit"`
22. `expect_not "-4 K below"`
23. `shot hot-spots`
24. `check_layout`
25. `key Escape`
26. `wait 10`
27. `scroll 1190 560 -500`
28. `wait 10`
29. `click_text Heat-up`
30. `wait_s 60`
31. `shot heat-up-end`
32. `check_layout`
33. `click 1325 518`
34. `wait 20`
35. `expect_not "over its limit"`
36. `expect_not "over its air limit"`

- Expected: nothing containing `over its air limit`
- Saw: found in the widget tree



Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
