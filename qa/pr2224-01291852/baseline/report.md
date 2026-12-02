# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 0 passed, 2 failed; 3 finding(s) (3 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796219742 (unix time), source at git 98761a7a3d.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Heat: a fan inside goes into the heat-up and is drawn on the heat map (2066-heat-fan-inside-is-drawn-and-used-in-heat-up) | Heat | 1366x768 | fail | F-001 | 4 |
| Heat: a fan inside goes into the heat-up and is drawn on the heat map (2066-heat-fan-inside-is-drawn-and-used-in-heat-up) | Heat | 1920x1080 | fail | F-002, F-003 | 3 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Heat | 1366x768 | `2D estimate and heat-up` not on screen | shots/2066-heat-fan-inside-is-drawn-and-used-in-heat-up-1366x768-01-finding-1.png |
| F-002 | S3 | Heat | 1920x1080 | `2D estimate and heat-up` not on screen | shots/2066-heat-fan-inside-is-drawn-and-used-in-heat-up-1920x1080-01-finding-2.png |
| F-003 | S3 | Heat | 1920x1080 | step failed: click_text Heat-up | shots/2066-heat-fan-inside-is-drawn-and-used-in-heat-up-1920x1080-03-finding-3.png |

### F-001 S3 `2D estimate and heat-up` not on screen

Scenario `2066-heat-fan-inside-is-drawn-and-used-in-heat-up` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 30`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `try click_text Cancel`
8. `wait 10`
9. `click_text "Settings for the next run"`
10. `wait 10`
11. `scroll 170 560 -400`
12. `wait 10`
13. `click_text "Add fan inside"`
14. `wait 10`
15. `expect "2D estimate and heat-up"`

- Expected: a control or text containing `2D estimate and heat-up`
- Saw: not found in the widget tree



### F-002 S3 `2D estimate and heat-up` not on screen

Scenario `2066-heat-fan-inside-is-drawn-and-used-in-heat-up` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 30`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `try click_text Cancel`
8. `wait 10`
9. `click_text "Settings for the next run"`
10. `wait 10`
11. `scroll 170 560 -400`
12. `wait 10`
13. `click_text "Add fan inside"`
14. `wait 10`
15. `expect "2D estimate and heat-up"`

- Expected: a control or text containing `2D estimate and heat-up`
- Saw: not found in the widget tree



### F-003 S3 step failed: click_text Heat-up

Scenario `2066-heat-fan-inside-is-drawn-and-used-in-heat-up` at 1920x1080. Kind: step.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 30`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `try click_text Cancel`
8. `wait 10`
9. `click_text "Settings for the next run"`
10. `wait 10`
11. `scroll 170 560 -400`
12. `wait 10`
13. `click_text "Add fan inside"`
14. `wait 10`
15. `expect "2D estimate and heat-up"`
16. `shot fan-added`
17. `check_layout`
18. `scroll 1190 450 400`
19. `wait 10`
20. `click_text Heat-up`

- Expected: the step runs
- Saw: no enabled widget labelled `Heat-up` (match 1)



Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
