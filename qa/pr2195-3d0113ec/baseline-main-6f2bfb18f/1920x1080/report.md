# KoperCAD QA run

Platform linux, window sizes 1920x1080. 2 run(s): 0 passed, 2 failed; 4 finding(s) (4 blocking, S1 to S3).

Program: `/tmp/s4/app-wm`, built 1796211448 (unix time), source at git 6f2bfb18fb.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Wire size check names a part whose wire range contradicts itself (187302-wire-size-check-names-unusable-part-data) | Check | 1366x768 | fail | F-001, F-002 | 3 |
| Wire size check names a part whose wire range contradicts itself (187302-wire-size-check-names-unusable-part-data) | Check | 1920x1080 | fail | F-003, F-004 | 3 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Check | 1366x768 | `cannot be used` not on screen | shots/187302-wire-size-check-names-unusable-part-data-1366x768-02-finding-1.png |
| F-002 | S3 | Check | 1366x768 | `not checked` not on screen | shots/187302-wire-size-check-names-unusable-part-data-1366x768-03-finding-2.png |
| F-003 | S3 | Check | 1920x1080 | `cannot be used` not on screen | shots/187302-wire-size-check-names-unusable-part-data-1920x1080-02-finding-3.png |
| F-004 | S3 | Check | 1920x1080 | `not checked` not on screen | shots/187302-wire-size-check-names-unusable-part-data-1920x1080-03-finding-4.png |

### F-001 S3 `cannot be used` not on screen

Scenario `187302-wire-size-check-names-unusable-part-data` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/connection-points-contradicting.novo`
2. `wait 20`
3. `key ctrl+k`
4. `text Problems`
5. `key enter`
6. `wait 10`
7. `shot issues`
8. `expect "cannot be used"`

- Expected: a control or text containing `cannot be used`
- Saw: not found in the widget tree

![F-001](shots/187302-wire-size-check-names-unusable-part-data-1366x768-02-finding-1.png)

### F-002 S3 `not checked` not on screen

Scenario `187302-wire-size-check-names-unusable-part-data` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/connection-points-contradicting.novo`
2. `wait 20`
3. `key ctrl+k`
4. `text Problems`
5. `key enter`
6. `wait 10`
7. `shot issues`
8. `expect "cannot be used"`
9. `expect "not checked"`

- Expected: a control or text containing `not checked`
- Saw: not found in the widget tree

![F-002](shots/187302-wire-size-check-names-unusable-part-data-1366x768-03-finding-2.png)

### F-003 S3 `cannot be used` not on screen

Scenario `187302-wire-size-check-names-unusable-part-data` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/connection-points-contradicting.novo`
2. `wait 20`
3. `key ctrl+k`
4. `text Problems`
5. `key enter`
6. `wait 10`
7. `shot issues`
8. `expect "cannot be used"`

- Expected: a control or text containing `cannot be used`
- Saw: not found in the widget tree

![F-003](shots/187302-wire-size-check-names-unusable-part-data-1920x1080-02-finding-3.png)

### F-004 S3 `not checked` not on screen

Scenario `187302-wire-size-check-names-unusable-part-data` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/connection-points-contradicting.novo`
2. `wait 20`
3. `key ctrl+k`
4. `text Problems`
5. `key enter`
6. `wait 10`
7. `shot issues`
8. `expect "cannot be used"`
9. `expect "not checked"`

- Expected: a control or text containing `not checked`
- Saw: not found in the widget tree

![F-004](shots/187302-wire-size-check-names-unusable-part-data-1920x1080-03-finding-4.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
