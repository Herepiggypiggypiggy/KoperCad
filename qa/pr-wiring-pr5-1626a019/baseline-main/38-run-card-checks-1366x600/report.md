# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 0 passed, 2 failed; 4 finding(s) (4 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796101453 (unix time), source at git 1626a01988.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Run card checks on a sized wire: tight corner, hot neighbour (1366x600, the foot of the card) (38-run-card-checks-1366x600) | 3D | 1366x768 | fail | F-001, F-002 | 5 |
| Run card checks on a sized wire: tight corner, hot neighbour (1366x600, the foot of the card) (38-run-card-checks-1366x600) | 3D | 1920x1080 | fail | F-003, F-004 | 5 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | 3D | 1366x768 | `Bend radius (model)` not on screen | shots/38-run-card-checks-1366x600-1366x768-04-finding-1.png |
| F-002 | S3 | 3D | 1366x768 | `Heat (model)` not on screen | shots/38-run-card-checks-1366x600-1366x768-05-finding-2.png |
| F-003 | S3 | 3D | 1920x1080 | `Bend radius (model)` not on screen | shots/38-run-card-checks-1366x600-1920x1080-04-finding-3.png |
| F-004 | S3 | 3D | 1920x1080 | `Heat (model)` not on screen | shots/38-run-card-checks-1366x600-1920x1080-05-finding-4.png |

### F-001 S3 `Bend radius (model)` not on screen

Scenario `38-run-card-checks-1366x600` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cable-checks.novo`
2. `wait 20`
3. `resize 1366 600`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `key ctrl+k`
8. `wait 3`
9. `text wire runs`
10. `wait 4`
11. `key Enter`
12. `wait 40`
13. `click 1120 320`
14. `wait 60`
15. `shot card-top`
16. `click 1296 108`
17. `wait 40`
18. `shot front-view`
19. `scroll 1250 400 -800`
20. `wait 10`
21. `shot card-foot`
22. `expect "Bend radius (model)"`

- Expected: a control or text containing `Bend radius (model)`
- Saw: not found in the widget tree

![F-001](shots/38-run-card-checks-1366x600-1366x768-04-finding-1.png)

### F-002 S3 `Heat (model)` not on screen

Scenario `38-run-card-checks-1366x600` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cable-checks.novo`
2. `wait 20`
3. `resize 1366 600`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `key ctrl+k`
8. `wait 3`
9. `text wire runs`
10. `wait 4`
11. `key Enter`
12. `wait 40`
13. `click 1120 320`
14. `wait 60`
15. `shot card-top`
16. `click 1296 108`
17. `wait 40`
18. `shot front-view`
19. `scroll 1250 400 -800`
20. `wait 10`
21. `shot card-foot`
22. `expect "Bend radius (model)"`
23. `expect "Heat (model)"`

- Expected: a control or text containing `Heat (model)`
- Saw: not found in the widget tree

![F-002](shots/38-run-card-checks-1366x600-1366x768-05-finding-2.png)

### F-003 S3 `Bend radius (model)` not on screen

Scenario `38-run-card-checks-1366x600` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cable-checks.novo`
2. `wait 20`
3. `resize 1366 600`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `key ctrl+k`
8. `wait 3`
9. `text wire runs`
10. `wait 4`
11. `key Enter`
12. `wait 40`
13. `click 1120 320`
14. `wait 60`
15. `shot card-top`
16. `click 1296 108`
17. `wait 40`
18. `shot front-view`
19. `scroll 1250 400 -800`
20. `wait 10`
21. `shot card-foot`
22. `expect "Bend radius (model)"`

- Expected: a control or text containing `Bend radius (model)`
- Saw: not found in the widget tree

![F-003](shots/38-run-card-checks-1366x600-1920x1080-04-finding-3.png)

### F-004 S3 `Heat (model)` not on screen

Scenario `38-run-card-checks-1366x600` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cable-checks.novo`
2. `wait 20`
3. `resize 1366 600`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `key ctrl+k`
8. `wait 3`
9. `text wire runs`
10. `wait 4`
11. `key Enter`
12. `wait 40`
13. `click 1120 320`
14. `wait 60`
15. `shot card-top`
16. `click 1296 108`
17. `wait 40`
18. `shot front-view`
19. `scroll 1250 400 -800`
20. `wait 10`
21. `shot card-foot`
22. `expect "Bend radius (model)"`
23. `expect "Heat (model)"`

- Expected: a control or text containing `Heat (model)`
- Saw: not found in the widget tree

![F-004](shots/38-run-card-checks-1366x600-1920x1080-05-finding-4.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
