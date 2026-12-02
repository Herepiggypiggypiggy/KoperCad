# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 0 passed, 2 failed; 4 finding(s) (4 blocking, S1 to S3).

Program: `/tmp/kc-target2/debug/kopercad`, built 1796161812 (unix time), source at git 01d2af6af0.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Heat: the Switch heat on command switches Heat on and a second run leaves it on (2058-switch-heat-on-command-never-hides) | Heat | 1366x768 | fail | F-001, F-002 | 4 |
| Heat: the Switch heat on command switches Heat on and a second run leaves it on (2058-switch-heat-on-command-never-hides) | Heat | 1920x1080 | fail | F-003, F-004 | 4 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Heat | 1366x768 | `Settings for the next run` not on screen | shots/2058-switch-heat-on-command-never-hides-1366x768-01-finding-1.png |
| F-002 | S3 | Heat | 1366x768 | `Settings for the next run` not on screen | shots/2058-switch-heat-on-command-never-hides-1366x768-03-finding-2.png |
| F-003 | S3 | Heat | 1920x1080 | `Settings for the next run` not on screen | shots/2058-switch-heat-on-command-never-hides-1920x1080-01-finding-3.png |
| F-004 | S3 | Heat | 1920x1080 | `Settings for the next run` not on screen | shots/2058-switch-heat-on-command-never-hides-1920x1080-03-finding-4.png |

### F-001 S3 `Settings for the next run` not on screen

Scenario `2058-switch-heat-on-command-never-hides` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `key ctrl+k`
6. `wait 4`
7. `text switch heat on`
8. `wait 6`
9. `key Enter`
10. `wait 5`
11. `try click_text Cancel`
12. `wait 10`
13. `expect "Settings for the next run"`

- Expected: a control or text containing `Settings for the next run`
- Saw: not found in the widget tree


### F-002 S3 `Settings for the next run` not on screen

Scenario `2058-switch-heat-on-command-never-hides` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `key ctrl+k`
6. `wait 4`
7. `text switch heat on`
8. `wait 6`
9. `key Enter`
10. `wait 5`
11. `try click_text Cancel`
12. `wait 10`
13. `expect "Settings for the next run"`
14. `shot shown`
15. `key ctrl+k`
16. `wait 4`
17. `text switch heat on`
18. `wait 6`
19. `key Enter`
20. `wait 5`
21. `expect "Settings for the next run"`

- Expected: a control or text containing `Settings for the next run`
- Saw: not found in the widget tree


### F-003 S3 `Settings for the next run` not on screen

Scenario `2058-switch-heat-on-command-never-hides` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `key ctrl+k`
6. `wait 4`
7. `text switch heat on`
8. `wait 6`
9. `key Enter`
10. `wait 5`
11. `try click_text Cancel`
12. `wait 10`
13. `expect "Settings for the next run"`

- Expected: a control or text containing `Settings for the next run`
- Saw: not found in the widget tree


### F-004 S3 `Settings for the next run` not on screen

Scenario `2058-switch-heat-on-command-never-hides` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `key ctrl+k`
6. `wait 4`
7. `text switch heat on`
8. `wait 6`
9. `key Enter`
10. `wait 5`
11. `try click_text Cancel`
12. `wait 10`
13. `expect "Settings for the next run"`
14. `shot shown`
15. `key ctrl+k`
16. `wait 4`
17. `text switch heat on`
18. `wait 6`
19. `key Enter`
20. `wait 5`
21. `expect "Settings for the next run"`

- Expected: a control or text containing `Settings for the next run`
- Saw: not found in the widget tree


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
