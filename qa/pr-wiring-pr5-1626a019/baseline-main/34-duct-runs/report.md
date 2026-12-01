# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 0 passed, 2 failed; 4 finding(s) (4 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796101453 (unix time), source at git 1626a01988.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Duct runs: pick a duct in 3D, read the runs in it (1366x768) (34-duct-runs) | 3D | 1366x768 | fail | F-001, F-002 | 4 |
| Duct runs: pick a duct in 3D, read the runs in it (1366x768) (34-duct-runs) | 3D | 1920x1080 | fail | F-003, F-004 | 4 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | 3D | 1366x768 | `Duct runs` not on screen | shots/34-duct-runs-1366x768-03-finding-1.png |
| F-002 | S3 | 3D | 1366x768 | `runs,` not on screen | shots/34-duct-runs-1366x768-04-finding-2.png |
| F-003 | S3 | 3D | 1920x1080 | `Duct runs` not on screen | shots/34-duct-runs-1920x1080-03-finding-3.png |
| F-004 | S3 | 3D | 1920x1080 | `runs,` not on screen | shots/34-duct-runs-1920x1080-04-finding-4.png |

### F-001 S3 `Duct runs` not on screen

Scenario `34-duct-runs` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `resize 1366 768`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `shot before`
8. `click 800 330`
9. `wait 60`
10. `shot duct-picked`
11. `expect "Duct runs"`

- Expected: a control or text containing `Duct runs`
- Saw: not found in the widget tree

![F-001](shots/34-duct-runs-1366x768-03-finding-1.png)

### F-002 S3 `runs,` not on screen

Scenario `34-duct-runs` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `resize 1366 768`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `shot before`
8. `click 800 330`
9. `wait 60`
10. `shot duct-picked`
11. `expect "Duct runs"`
12. `expect "runs,"`

- Expected: a control or text containing `runs,`
- Saw: not found in the widget tree

![F-002](shots/34-duct-runs-1366x768-04-finding-2.png)

### F-003 S3 `Duct runs` not on screen

Scenario `34-duct-runs` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `resize 1366 768`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `shot before`
8. `click 800 330`
9. `wait 60`
10. `shot duct-picked`
11. `expect "Duct runs"`

- Expected: a control or text containing `Duct runs`
- Saw: not found in the widget tree

![F-003](shots/34-duct-runs-1920x1080-03-finding-3.png)

### F-004 S3 `runs,` not on screen

Scenario `34-duct-runs` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `resize 1366 768`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `shot before`
8. `click 800 330`
9. `wait 60`
10. `shot duct-picked`
11. `expect "Duct runs"`
12. `expect "runs,"`

- Expected: a control or text containing `runs,`
- Saw: not found in the widget tree

![F-004](shots/34-duct-runs-1920x1080-04-finding-4.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
