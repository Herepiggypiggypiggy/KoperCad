# KoperCAD QA run

Platform linux, window sizes 1920x1080. 2 run(s): 0 passed, 2 failed; 6 finding(s) (6 blocking, S1 to S3).

Program: `/tmp/s4/app-tm`, built 1796218566 (unix time), source at git ed03231a68.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Device table: every device as an editable table with Apply, Copy and Reload (187801-device-table-window) | Parts | 1366x768 | fail | F-001, F-002, F-003 | 4 |
| Device table: every device as an editable table with Apply, Copy and Reload (187801-device-table-window) | Parts | 1920x1080 | fail | F-004, F-005, F-006 | 4 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Parts | 1366x768 | `Device table` not on screen | shots/187801-device-table-window-1366x768-02-finding-1.png |
| F-002 | S3 | Parts | 1366x768 | `Description` not on screen | shots/187801-device-table-window-1366x768-03-finding-2.png |
| F-003 | S3 | Parts | 1366x768 | step failed: expect_enabled "Apply" | shots/187801-device-table-window-1366x768-04-finding-3.png |
| F-004 | S3 | Parts | 1920x1080 | `Device table` not on screen | shots/187801-device-table-window-1920x1080-02-finding-4.png |
| F-005 | S3 | Parts | 1920x1080 | `Description` not on screen | shots/187801-device-table-window-1920x1080-03-finding-5.png |
| F-006 | S3 | Parts | 1920x1080 | step failed: expect_enabled "Apply" | shots/187801-device-table-window-1920x1080-04-finding-6.png |

### F-001 S3 `Device table` not on screen

Scenario `187801-device-table-window` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text device table`
5. `wait 8`
6. `key Enter`
7. `wait 15`
8. `shot device-table`
9. `expect "Device table"`

- Expected: a control or text containing `Device table`
- Saw: not found in the widget tree

![F-001](shots/187801-device-table-window-1366x768-02-finding-1.png)

### F-002 S3 `Description` not on screen

Scenario `187801-device-table-window` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text device table`
5. `wait 8`
6. `key Enter`
7. `wait 15`
8. `shot device-table`
9. `expect "Device table"`
10. `expect "Description"`

- Expected: a control or text containing `Description`
- Saw: not found in the widget tree

![F-002](shots/187801-device-table-window-1366x768-03-finding-2.png)

### F-003 S3 step failed: expect_enabled "Apply"

Scenario `187801-device-table-window` at 1366x768. Kind: step.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text device table`
5. `wait 8`
6. `key Enter`
7. `wait 15`
8. `shot device-table`
9. `expect "Device table"`
10. `expect "Description"`
11. `expect_enabled "Apply"`

- Expected: the step runs
- Saw: no control labelled `Apply` (near: )

![F-003](shots/187801-device-table-window-1366x768-04-finding-3.png)

### F-004 S3 `Device table` not on screen

Scenario `187801-device-table-window` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text device table`
5. `wait 8`
6. `key Enter`
7. `wait 15`
8. `shot device-table`
9. `expect "Device table"`

- Expected: a control or text containing `Device table`
- Saw: not found in the widget tree

![F-004](shots/187801-device-table-window-1920x1080-02-finding-4.png)

### F-005 S3 `Description` not on screen

Scenario `187801-device-table-window` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text device table`
5. `wait 8`
6. `key Enter`
7. `wait 15`
8. `shot device-table`
9. `expect "Device table"`
10. `expect "Description"`

- Expected: a control or text containing `Description`
- Saw: not found in the widget tree

![F-005](shots/187801-device-table-window-1920x1080-03-finding-5.png)

### F-006 S3 step failed: expect_enabled "Apply"

Scenario `187801-device-table-window` at 1920x1080. Kind: step.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text device table`
5. `wait 8`
6. `key Enter`
7. `wait 15`
8. `shot device-table`
9. `expect "Device table"`
10. `expect "Description"`
11. `expect_enabled "Apply"`

- Expected: the step runs
- Saw: no control labelled `Apply` (near: )

![F-006](shots/187801-device-table-window-1920x1080-04-finding-6.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
