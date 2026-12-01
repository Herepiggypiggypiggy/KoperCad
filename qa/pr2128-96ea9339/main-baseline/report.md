# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 6 run(s): 2 passed, 4 failed; 10 finding(s) (10 blocking, S1 to S3).

Program: `/home/user/target-shared/debug/kopercad`, built 1796141893 (unix time), source at git f136c26274.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Cabinet table: an 80 character tag does not push the other columns off the screen (20112-table-cuts-a-very-long-tag) | Cabinet | 1366x768 | pass | - | 1 |
| Cabinet table: an 80 character tag does not push the other columns off the screen (20112-table-cuts-a-very-long-tag) | Cabinet | 1920x1080 | pass | - | 1 |
| Cabinet: a plate width typed above the limit says it is limited, and a decimal comma works (20113-plate-width-limit-says-so) | Cabinet | 1366x768 | fail | F-001, F-002 | 4 |
| Cabinet: a plate width typed above the limit says it is limited, and a decimal comma works (20114-plate-width-limit-says-so-1920) | Cabinet | 1920x1080 | fail | F-003, F-004 | 4 |
| Recover a damaged project: the report names the cabinet whose plate was repaired (20115-recovered-copy-names-the-repaired-plate) | Cabinet | 1366x768 | fail | F-005, F-006, F-007 | 3 |
| Recover a damaged project: the report names the cabinet whose plate was repaired (20115-recovered-copy-names-the-repaired-plate) | Cabinet | 1920x1080 | fail | F-008, F-009, F-010 | 3 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Cabinet | 1366x768 | `Width is limited to` not on screen | shots/20113-plate-width-limit-says-so-1366x768-02-finding-1.png |
| F-002 | S3 | Cabinet | 1366x768 | `640.5` not on screen | shots/20113-plate-width-limit-says-so-1366x768-04-finding-2.png |
| F-003 | S3 | Cabinet | 1920x1080 | `Width is limited to` not on screen | shots/20114-plate-width-limit-says-so-1920-1920x1080-02-finding-3.png |
| F-004 | S3 | Cabinet | 1920x1080 | `640.5` not on screen | shots/20114-plate-width-limit-says-so-1920-1920x1080-04-finding-4.png |
| F-005 | S3 | Cabinet | 1366x768 | `recovered copy` not on screen | shots/20115-recovered-copy-names-the-repaired-plate-1366x768-01-finding-5.png |
| F-006 | S3 | Cabinet | 1366x768 | `Recover a damaged project` not on screen | shots/20115-recovered-copy-names-the-repaired-plate-1366x768-02-finding-6.png |
| F-007 | S3 | Cabinet | 1366x768 | step failed: click_text "Recovered copy: check every page" | shots/20115-recovered-copy-names-the-repaired-plate-1366x768-03-finding-7.png |
| F-008 | S3 | Cabinet | 1920x1080 | `recovered copy` not on screen | shots/20115-recovered-copy-names-the-repaired-plate-1920x1080-01-finding-8.png |
| F-009 | S3 | Cabinet | 1920x1080 | `Recover a damaged project` not on screen | shots/20115-recovered-copy-names-the-repaired-plate-1920x1080-02-finding-9.png |
| F-010 | S3 | Cabinet | 1920x1080 | step failed: click_text "Recovered copy: check every page" | shots/20115-recovered-copy-names-the-repaired-plate-1920x1080-03-finding-10.png |

### F-001 S3 `Width is limited to` not on screen

Scenario `20113-plate-width-limit-says-so` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-long-tag.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Plate setup"`
6. `wait 30`
7. `click_text "800" #1`
8. `wait 6`
9. `key ctrl+a`
10. `text 99999`
11. `key Return`
12. `wait 12`
13. `shot limited`
14. `expect "Width is limited to"`

- Expected: a control or text containing `Width is limited to`
- Saw: not found in the widget tree

![F-001](shots/20113-plate-width-limit-says-so-1366x768-02-finding-1.png)

### F-002 S3 `640.5` not on screen

Scenario `20113-plate-width-limit-says-so` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-long-tag.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Plate setup"`
6. `wait 30`
7. `click_text "800" #1`
8. `wait 6`
9. `key ctrl+a`
10. `text 99999`
11. `key Return`
12. `wait 12`
13. `shot limited`
14. `expect "Width is limited to"`
15. `click_text "5000" #1`
16. `wait 6`
17. `key ctrl+a`
18. `text 640,5`
19. `key Return`
20. `wait 12`
21. `shot comma`
22. `expect "640.5"`

- Expected: a control or text containing `640.5`
- Saw: not found in the widget tree

![F-002](shots/20113-plate-width-limit-says-so-1366x768-04-finding-2.png)

### F-003 S3 `Width is limited to` not on screen

Scenario `20114-plate-width-limit-says-so-1920` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-long-tag.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Plate setup"`
6. `wait 30`
7. `click_text "800" #1`
8. `wait 6`
9. `key ctrl+a`
10. `text 99999`
11. `key Return`
12. `wait 12`
13. `shot limited`
14. `expect "Width is limited to"`

- Expected: a control or text containing `Width is limited to`
- Saw: not found in the widget tree

![F-003](shots/20114-plate-width-limit-says-so-1920-1920x1080-02-finding-3.png)

### F-004 S3 `640.5` not on screen

Scenario `20114-plate-width-limit-says-so-1920` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-long-tag.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Plate setup"`
6. `wait 30`
7. `click_text "800" #1`
8. `wait 6`
9. `key ctrl+a`
10. `text 99999`
11. `key Return`
12. `wait 12`
13. `shot limited`
14. `expect "Width is limited to"`
15. `click_text "5000" #1`
16. `wait 6`
17. `key ctrl+a`
18. `text 640,5`
19. `key Return`
20. `wait 12`
21. `shot comma`
22. `expect "640.5"`

- Expected: a control or text containing `640.5`
- Saw: not found in the widget tree

![F-004](shots/20114-plate-width-limit-says-so-1920-1920x1080-04-finding-4.png)

### F-005 S3 `recovered copy` not on screen

Scenario `20115-recovered-copy-names-the-repaired-plate` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/damaged-bad-plate.novo`
2. `wait 30`
3. `expect "recovered copy"`

- Expected: a control or text containing `recovered copy`
- Saw: not found in the widget tree

![F-005](shots/20115-recovered-copy-names-the-repaired-plate-1366x768-01-finding-5.png)

### F-006 S3 `Recover a damaged project` not on screen

Scenario `20115-recovered-copy-names-the-repaired-plate` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/damaged-bad-plate.novo`
2. `wait 30`
3. `expect "recovered copy"`
4. `expect "Recover a damaged project"`

- Expected: a control or text containing `Recover a damaged project`
- Saw: not found in the widget tree

![F-006](shots/20115-recovered-copy-names-the-repaired-plate-1366x768-02-finding-6.png)

### F-007 S3 step failed: click_text "Recovered copy: check every page"

Scenario `20115-recovered-copy-names-the-repaired-plate` at 1366x768. Kind: step.

Steps:

1. `open qa/fixtures/damaged-bad-plate.novo`
2. `wait 30`
3. `expect "recovered copy"`
4. `expect "Recover a damaged project"`
5. `click_text "Recovered copy: check every page"`

- Expected: the step runs
- Saw: no enabled widget labelled `Recovered copy: check every page` (match 1)

![F-007](shots/20115-recovered-copy-names-the-repaired-plate-1366x768-03-finding-7.png)

### F-008 S3 `recovered copy` not on screen

Scenario `20115-recovered-copy-names-the-repaired-plate` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/damaged-bad-plate.novo`
2. `wait 30`
3. `expect "recovered copy"`

- Expected: a control or text containing `recovered copy`
- Saw: not found in the widget tree

![F-008](shots/20115-recovered-copy-names-the-repaired-plate-1920x1080-01-finding-8.png)

### F-009 S3 `Recover a damaged project` not on screen

Scenario `20115-recovered-copy-names-the-repaired-plate` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/damaged-bad-plate.novo`
2. `wait 30`
3. `expect "recovered copy"`
4. `expect "Recover a damaged project"`

- Expected: a control or text containing `Recover a damaged project`
- Saw: not found in the widget tree

![F-009](shots/20115-recovered-copy-names-the-repaired-plate-1920x1080-02-finding-9.png)

### F-010 S3 step failed: click_text "Recovered copy: check every page"

Scenario `20115-recovered-copy-names-the-repaired-plate` at 1920x1080. Kind: step.

Steps:

1. `open qa/fixtures/damaged-bad-plate.novo`
2. `wait 30`
3. `expect "recovered copy"`
4. `expect "Recover a damaged project"`
5. `click_text "Recovered copy: check every page"`

- Expected: the step runs
- Saw: no enabled widget labelled `Recovered copy: check every page` (match 1)

![F-010](shots/20115-recovered-copy-names-the-repaired-plate-1920x1080-03-finding-10.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
