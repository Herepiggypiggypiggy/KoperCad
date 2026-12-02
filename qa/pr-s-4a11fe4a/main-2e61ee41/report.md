# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 0 passed, 2 failed; 4 finding(s) (4 blocking, S1 to S3).

Program: `/tmp/kc-target-main/debug/kopercad`, built 1796224698 (unix time), source at git 2e61ee4193.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Save as onto a damaged project file refuses and says why (188006-save-as-onto-a-damaged-project-is-refused) | Project | 1366x768 | fail | F-001, F-002 | 3 |
| Save as onto a damaged project file refuses and says why (188006-save-as-onto-a-damaged-project-is-refused) | Project | 1920x1080 | fail | F-003, F-004 | 3 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Project | 1366x768 | `was not replaced` not on screen | shots/188006-save-as-onto-a-damaged-project-is-refused-1366x768-02-finding-1.png |
| F-002 | S3 | Project | 1366x768 | `Saved /` is on screen | shots/188006-save-as-onto-a-damaged-project-is-refused-1366x768-03-finding-2.png |
| F-003 | S3 | Project | 1920x1080 | `was not replaced` not on screen | shots/188006-save-as-onto-a-damaged-project-is-refused-1920x1080-02-finding-3.png |
| F-004 | S3 | Project | 1920x1080 | `Saved /` is on screen | shots/188006-save-as-onto-a-damaged-project-is-refused-1920x1080-03-finding-4.png |

### F-001 S3 `was not replaced` not on screen

Scenario `188006-save-as-onto-a-damaged-project-is-refused` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog qa/fixtures/damaged-project-no-meta.novo`
4. `key ctrl+k`
5. `wait 4`
6. `text "save as"`
7. `wait 6`
8. `key Enter`
9. `wait 12`
10. `shot refused`
11. `expect "was not replaced"`

- Expected: a control or text containing `was not replaced`
- Saw: not found in the widget tree

![F-001](shots/188006-save-as-onto-a-damaged-project-is-refused-1366x768-02-finding-1.png)

### F-002 S3 `Saved /` is on screen

Scenario `188006-save-as-onto-a-damaged-project-is-refused` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog qa/fixtures/damaged-project-no-meta.novo`
4. `key ctrl+k`
5. `wait 4`
6. `text "save as"`
7. `wait 6`
8. `key Enter`
9. `wait 12`
10. `shot refused`
11. `expect "was not replaced"`
12. `expect_not "Saved /"`

- Expected: nothing containing `Saved /`
- Saw: found in the widget tree

![F-002](shots/188006-save-as-onto-a-damaged-project-is-refused-1366x768-03-finding-2.png)

### F-003 S3 `was not replaced` not on screen

Scenario `188006-save-as-onto-a-damaged-project-is-refused` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog qa/fixtures/damaged-project-no-meta.novo`
4. `key ctrl+k`
5. `wait 4`
6. `text "save as"`
7. `wait 6`
8. `key Enter`
9. `wait 12`
10. `shot refused`
11. `expect "was not replaced"`

- Expected: a control or text containing `was not replaced`
- Saw: not found in the widget tree

![F-003](shots/188006-save-as-onto-a-damaged-project-is-refused-1920x1080-02-finding-3.png)

### F-004 S3 `Saved /` is on screen

Scenario `188006-save-as-onto-a-damaged-project-is-refused` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog qa/fixtures/damaged-project-no-meta.novo`
4. `key ctrl+k`
5. `wait 4`
6. `text "save as"`
7. `wait 6`
8. `key Enter`
9. `wait 12`
10. `shot refused`
11. `expect "was not replaced"`
12. `expect_not "Saved /"`

- Expected: nothing containing `Saved /`
- Saw: found in the widget tree

![F-004](shots/188006-save-as-onto-a-damaged-project-is-refused-1920x1080-03-finding-4.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
