# KoperCAD QA run

Platform linux, window sizes 1366x768. 2 run(s): 0 passed, 2 failed; 2 finding(s) (2 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796215622 (unix time), source at git 0b2b2bda3a.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Heat: The balance does not round a small wire heat down to 0 W (2064-heat-balance-keeps-small-wire-heat) | Heat | 1366x768 | fail | F-001 | 3 |
| Heat: The balance does not round a small wire heat down to 0 W (2064-heat-balance-keeps-small-wire-heat) | Heat | 1920x1080 | fail | F-002 | 3 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Heat | 1366x768 | `ducts 0.4 W` not on screen | shots/2064-heat-balance-keeps-small-wire-heat-1366x768-03-finding-1.png |
| F-002 | S3 | Heat | 1920x1080 | `ducts 0.4 W` not on screen | shots/2064-heat-balance-keeps-small-wire-heat-1920x1080-03-finding-2.png |

### F-001 S3 `ducts 0.4 W` not on screen

Scenario `2064-heat-balance-keeps-small-wire-heat` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-wire-heat.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `wait_s 10`
6. `click_text Heat #1`
7. `wait 20`
8. `try click_text Cancel`
9. `wait 10`
10. `click_text "Settings for the next run"`
11. `wait 10`
12. `click_text Quick`
13. `wait 10`
14. `click_text Simulate #2`
15. `wait_s 200`
16. `shot result`
17. `click_text "Cooling selection"`
18. `wait 10`
19. `scroll 870 550 -120`
20. `wait 10`
21. `click_text "The balance"`
22. `wait 10`
23. `scroll 870 550 -120`
24. `wait 10`
25. `shot balance`
26. `expect "ducts 0.4 W"`

- Expected: a control or text containing `ducts 0.4 W`
- Saw: not found in the widget tree


### F-002 S3 `ducts 0.4 W` not on screen

Scenario `2064-heat-balance-keeps-small-wire-heat` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-wire-heat.novo`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `wait_s 10`
6. `click_text Heat #1`
7. `wait 20`
8. `try click_text Cancel`
9. `wait 10`
10. `click_text "Settings for the next run"`
11. `wait 10`
12. `click_text Quick`
13. `wait 10`
14. `click_text Simulate #2`
15. `wait_s 200`
16. `shot result`
17. `click_text "Cooling selection"`
18. `wait 10`
19. `scroll 870 550 -120`
20. `wait 10`
21. `click_text "The balance"`
22. `wait 10`
23. `scroll 870 550 -120`
24. `wait 10`
25. `shot balance`
26. `expect "ducts 0.4 W"`

- Expected: a control or text containing `ducts 0.4 W`
- Saw: not found in the widget tree


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
