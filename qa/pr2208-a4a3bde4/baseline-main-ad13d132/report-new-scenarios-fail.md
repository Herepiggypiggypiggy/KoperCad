# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 0 passed, 2 failed; 2 finding(s) (2 blocking, S1 to S3).

Program: `/tmp/ctarget-main/debug/kopercad`, built 1796217877 (unix time), source at git ad13d13230.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| R makes the wire turn the other way out of a pin (21281-r-flips-the-elbow-out-of-a-pin) | Schematic | 1366x768 | fail | F-001 | 2 |
| R makes the wire turn the other way out of a pin (1920) (21282-r-flips-the-elbow-out-of-a-pin-1920) | Schematic | 1920x1080 | fail | F-002 | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Schematic | 1366x768 | `wire bends: 124.0,` not in the project data | shots/21281-r-flips-the-elbow-out-of-a-pin-1366x768-02-finding-1.png |
| F-002 | S3 | Schematic | 1920x1080 | `wire bends: 124.0,` not in the project data | shots/21282-r-flips-the-elbow-out-of-a-pin-1920-1920x1080-02-finding-2.png |

### F-001 S3 `wire bends: 124.0,` not in the project data

Scenario `21281-r-flips-the-elbow-out-of-a-pin` at 1366x768. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key q`
4. `text coil`
5. `key Return`
6. `click 400 180`
7. `wait 10`
8. `key Escape`
9. `wait 6`
10. `key q`
11. `text coil`
12. `key Return`
13. `click 700 400`
14. `wait 10`
15. `key Escape`
16. `wait 6`
17. `key Escape`
18. `wait 6`
19. `key w`
20. `wait 6`
21. `click 401 209`
22. `wait 6`
23. `move 520 300`
24. `wait 6`
25. `key r`
26. `wait 6`
27. `click 520 300`
28. `wait 6`
29. `click 701 397`
30. `wait 10`
31. `shot flipped-wire`
32. `expect_scene "wire bends: 124.0,"`

- Expected: the scene dump contains `wire bends: 124.0,`
- Saw: not found

![F-001](shots/21281-r-flips-the-elbow-out-of-a-pin-1366x768-02-finding-1.png)

### F-002 S3 `wire bends: 124.0,` not in the project data

Scenario `21282-r-flips-the-elbow-out-of-a-pin-1920` at 1920x1080. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key q`
4. `text coil`
5. `key Return`
6. `click 650 228`
7. `wait 10`
8. `key Escape`
9. `wait 6`
10. `key q`
11. `text coil`
12. `key Return`
13. `click 1097 556`
14. `wait 10`
15. `key Escape`
16. `wait 6`
17. `key Escape`
18. `wait 6`
19. `key w`
20. `wait 6`
21. `click 652 272`
22. `wait 6`
23. `move 829 407`
24. `wait 6`
25. `key r`
26. `wait 6`
27. `click 829 407`
28. `wait 6`
29. `click 1099 552`
30. `wait 10`
31. `shot flipped-wire`
32. `expect_scene "wire bends: 124.0,"`

- Expected: the scene dump contains `wire bends: 124.0,`
- Saw: not found

![F-002](shots/21282-r-flips-the-elbow-out-of-a-pin-1920-1920x1080-02-finding-2.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
