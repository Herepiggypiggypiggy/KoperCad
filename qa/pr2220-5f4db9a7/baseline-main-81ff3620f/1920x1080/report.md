# KoperCAD QA run

Platform linux, window sizes 1920x1080. 2 run(s): 0 passed, 2 failed; 4 finding(s) (4 blocking, S1 to S3).

Program: `/tmp/s4/app-km`, built 1796219282 (unix time), source at git 81ff3620f0.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Custom device creator can add the device to the parts catalog (187901-custom-device-creator-parts-catalog) | Parts | 1366x768 | fail | F-001, F-002 | 2 |
| Custom device creator can add the device to the parts catalog (187901-custom-device-creator-parts-catalog) | Parts | 1920x1080 | fail | F-003, F-004 | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Parts | 1366x768 | `Parts catalog` not on screen | shots/187901-custom-device-creator-parts-catalog-1366x768-01-finding-1.png |
| F-002 | S3 | Parts | 1366x768 | step failed: click_text "Parts catalog" | shots/187901-custom-device-creator-parts-catalog-1366x768-02-finding-2.png |
| F-003 | S3 | Parts | 1920x1080 | `Parts catalog` not on screen | shots/187901-custom-device-creator-parts-catalog-1920x1080-01-finding-3.png |
| F-004 | S3 | Parts | 1920x1080 | step failed: click_text "Parts catalog" | shots/187901-custom-device-creator-parts-catalog-1920x1080-02-finding-4.png |

### F-001 S3 `Parts catalog` not on screen

Scenario `187901-custom-device-creator-parts-catalog` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text custom device`
5. `wait 8`
6. `key Enter`
7. `wait 15`
8. `expect "Parts catalog"`

- Expected: a control or text containing `Parts catalog`
- Saw: not found in the widget tree

![F-001](shots/187901-custom-device-creator-parts-catalog-1366x768-01-finding-1.png)

### F-002 S3 step failed: click_text "Parts catalog"

Scenario `187901-custom-device-creator-parts-catalog` at 1366x768. Kind: step.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text custom device`
5. `wait 8`
6. `key Enter`
7. `wait 15`
8. `expect "Parts catalog"`
9. `click_text "Parts catalog"`

- Expected: the step runs
- Saw: no enabled widget labelled `Parts catalog` (match 1)

![F-002](shots/187901-custom-device-creator-parts-catalog-1366x768-02-finding-2.png)

### F-003 S3 `Parts catalog` not on screen

Scenario `187901-custom-device-creator-parts-catalog` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text custom device`
5. `wait 8`
6. `key Enter`
7. `wait 15`
8. `expect "Parts catalog"`

- Expected: a control or text containing `Parts catalog`
- Saw: not found in the widget tree

![F-003](shots/187901-custom-device-creator-parts-catalog-1920x1080-01-finding-3.png)

### F-004 S3 step failed: click_text "Parts catalog"

Scenario `187901-custom-device-creator-parts-catalog` at 1920x1080. Kind: step.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `text custom device`
5. `wait 8`
6. `key Enter`
7. `wait 15`
8. `expect "Parts catalog"`
9. `click_text "Parts catalog"`

- Expected: the step runs
- Saw: no enabled widget labelled `Parts catalog` (match 1)

![F-004](shots/187901-custom-device-creator-parts-catalog-1920x1080-02-finding-4.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
