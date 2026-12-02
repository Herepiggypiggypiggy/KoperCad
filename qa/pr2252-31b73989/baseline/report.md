# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 0 passed, 2 failed; 2 finding(s) (2 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796224755 (unix time), source at git 2e61ee4193.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Heat: exporting a run that stopped before it settled says it is not converged (2067-heat-paraview-export-says-not-converged) | Heat | 1366x768 | fail | F-001 | 2 |
| Heat: exporting a run that stopped before it settled says it is not converged (2067-heat-paraview-export-says-not-converged) | Heat | 1920x1080 | fail | F-002 | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Heat | 1366x768 | `exported temperatures are not final` not on screen | shots/2067-heat-paraview-export-says-not-converged-1366x768-01-finding-1.png |
| F-002 | S3 | Heat | 1920x1080 | `exported temperatures are not final` not on screen | shots/2067-heat-paraview-export-says-not-converged-1920x1080-01-finding-2.png |

### F-001 S3 `exported temperatures are not final` not on screen

Scenario `2067-heat-paraview-export-says-not-converged` at 1366x768. Kind: expect.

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
12. `wait 20`
13. `click_text "Settings for the next run"`
14. `wait 10`
15. `click_text Quick`
16. `wait 10`
17. `click_text Simulate #2`
18. `wait_s 6`
19. `click_text Cancel`
20. `wait 20`
21. `click_text ParaView`
22. `wait 20`
23. `expect "exported temperatures are not final"`

- Expected: a control or text containing `exported temperatures are not final`
- Saw: not found in the widget tree



### F-002 S3 `exported temperatures are not final` not on screen

Scenario `2067-heat-paraview-export-says-not-converged` at 1920x1080. Kind: expect.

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
12. `wait 20`
13. `click_text "Settings for the next run"`
14. `wait 10`
15. `click_text Quick`
16. `wait 10`
17. `click_text Simulate #2`
18. `wait_s 6`
19. `click_text Cancel`
20. `wait 20`
21. `click_text ParaView`
22. `wait 20`
23. `expect "exported temperatures are not final"`

- Expected: a control or text containing `exported temperatures are not final`
- Saw: not found in the widget tree



Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
