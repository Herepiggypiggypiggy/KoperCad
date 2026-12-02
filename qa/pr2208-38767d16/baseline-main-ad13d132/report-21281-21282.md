# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 6 run(s): 2 passed, 4 failed; 6 finding(s) (6 blocking, S1 to S3).

Program: `/tmp/ctarget-main/debug/kopercad`, built 1796219053 (unix time), source at git ad13d13230.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| R makes the wire turn the other way out of a pin (21281-r-flips-the-elbow-out-of-a-pin) | Schematic | 1366x768 | fail | F-001 | 2 |
| R makes the wire turn the other way out of a pin (1920) (21282-r-flips-the-elbow-out-of-a-pin-1920) | Schematic | 1920x1080 | fail | F-002 | 2 |
| Page properties shows why a page number with a dot is refused, as you type (21291-page-number-dot-reason-in-the-form) | Schematic | 1366x768 | fail | F-003, F-004 | 3 |
| Page properties shows why a page number with a dot is refused, as you type (1920) (21292-page-number-dot-reason-in-the-form-1920) | Schematic | 1920x1080 | fail | F-005, F-006 | 3 |
| R turns a contactor coil that was picked by clicking its body (21293-r-turns-a-coil-picked-by-clicking-it) | Schematic | 1366x768 | pass | - | 1 |
| R turns a contactor coil that was picked by clicking its body (1920) (21294-r-turns-a-coil-picked-by-clicking-it-1920) | Schematic | 1920x1080 | pass | - | 1 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Schematic | 1366x768 | `wire bends: 124.0,` not in the project data | shots/21281-r-flips-the-elbow-out-of-a-pin-1366x768-02-finding-1.png |
| F-002 | S3 | Schematic | 1920x1080 | `wire bends: 124.0,` not in the project data | shots/21282-r-flips-the-elbow-out-of-a-pin-1920-1920x1080-02-finding-2.png |
| F-003 | S3 | Schematic | 1366x768 | `Page number:` not on screen | shots/21291-page-number-dot-reason-in-the-form-1366x768-02-finding-3.png |
| F-004 | S3 | Schematic | 1366x768 | `reserved` not on screen | shots/21291-page-number-dot-reason-in-the-form-1366x768-03-finding-4.png |
| F-005 | S3 | Schematic | 1920x1080 | `Page number:` not on screen | shots/21292-page-number-dot-reason-in-the-form-1920-1920x1080-02-finding-5.png |
| F-006 | S3 | Schematic | 1920x1080 | `reserved` not on screen | shots/21292-page-number-dot-reason-in-the-form-1920-1920x1080-03-finding-6.png |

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

### F-003 S3 `Page number:` not on screen

Scenario `21291-page-number-dot-reason-in-the-form` at 1366x768. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `click_text Pages`
4. `wait 20`
5. `click 150 253 right`
6. `wait 8`
7. `click_text "Properties…"`
8. `wait 10`
9. `key shift+Tab`
10. `key ctrl+a`
11. `text "1.5"`
12. `wait 8`
13. `shot dot-reason`
14. `expect "Page number:"`

- Expected: a control or text containing `Page number:`
- Saw: not found in the widget tree

![F-003](shots/21291-page-number-dot-reason-in-the-form-1366x768-02-finding-3.png)

### F-004 S3 `reserved` not on screen

Scenario `21291-page-number-dot-reason-in-the-form` at 1366x768. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `click_text Pages`
4. `wait 20`
5. `click 150 253 right`
6. `wait 8`
7. `click_text "Properties…"`
8. `wait 10`
9. `key shift+Tab`
10. `key ctrl+a`
11. `text "1.5"`
12. `wait 8`
13. `shot dot-reason`
14. `expect "Page number:"`
15. `expect "reserved"`

- Expected: a control or text containing `reserved`
- Saw: not found in the widget tree

![F-004](shots/21291-page-number-dot-reason-in-the-form-1366x768-03-finding-4.png)

### F-005 S3 `Page number:` not on screen

Scenario `21292-page-number-dot-reason-in-the-form-1920` at 1920x1080. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `click_text Pages`
4. `wait 20`
5. `click 170 190 right`
6. `wait 8`
7. `click_text "Properties…"`
8. `wait 10`
9. `key shift+Tab`
10. `key ctrl+a`
11. `text "1.5"`
12. `wait 8`
13. `shot dot-reason`
14. `expect "Page number:"`

- Expected: a control or text containing `Page number:`
- Saw: not found in the widget tree

![F-005](shots/21292-page-number-dot-reason-in-the-form-1920-1920x1080-02-finding-5.png)

### F-006 S3 `reserved` not on screen

Scenario `21292-page-number-dot-reason-in-the-form-1920` at 1920x1080. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `click_text Pages`
4. `wait 20`
5. `click 170 190 right`
6. `wait 8`
7. `click_text "Properties…"`
8. `wait 10`
9. `key shift+Tab`
10. `key ctrl+a`
11. `text "1.5"`
12. `wait 8`
13. `shot dot-reason`
14. `expect "Page number:"`
15. `expect "reserved"`

- Expected: a control or text containing `reserved`
- Saw: not found in the widget tree

![F-006](shots/21292-page-number-dot-reason-in-the-form-1920-1920x1080-03-finding-6.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
