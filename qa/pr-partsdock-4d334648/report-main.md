# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 0 passed, 2 failed; 2 finding(s) (2 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796208784 (unix time), source at git 86c5ede586.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Parts window docked at the side: the table keeps its width and the detail pane goes below it (1366x768) (20918-parts-docked-detail-below-the-table) | Parts | 1366x768 | fail | F-001 | 3 |
| Parts window docked at the side: the table keeps its width and the detail pane goes below it (1920x1080) (20919-parts-docked-detail-below-the-table-1920) | Parts | 1920x1080 | fail | F-002 | 3 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Parts | 1366x768 | `No part picked` is on screen | shots/20918-parts-docked-detail-below-the-table-1366x768-01-finding-1.png |
| F-002 | S3 | Parts | 1920x1080 | `No part picked` is on screen | shots/20919-parts-docked-detail-below-the-table-1920-1920x1080-01-finding-2.png |

### F-001 S3 `No part picked` is on screen

Scenario `20918-parts-docked-detail-below-the-table` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `key ctrl+k`
4. `wait 4`
5. `text parts`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `click 913 96`
10. `wait 30`
11. `expect "More"`
12. `expect_not "No part picked"`

- Expected: nothing containing `No part picked`
- Saw: found in the widget tree

![F-001](shots/20918-parts-docked-detail-below-the-table-1366x768-01-finding-1.png)

### F-002 S3 `No part picked` is on screen

Scenario `20919-parts-docked-detail-below-the-table-1920` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `key ctrl+k`
4. `wait 4`
5. `text parts`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `click 1704 80`
10. `wait 30`
11. `expect "More"`
12. `expect_not "No part picked"`

- Expected: nothing containing `No part picked`
- Saw: found in the widget tree

![F-002](shots/20919-parts-docked-detail-below-the-table-1920-1920x1080-01-finding-2.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
