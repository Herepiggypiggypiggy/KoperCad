# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 0 passed, 2 failed; 2 finding(s) (2 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796165800 (unix time), source at git 71b00e218f.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| New cabinet: a STEP solid far too small for an enclosure is refused in words, not silently dropped (2059-new-cabinet-tiny-step-refused) | Cabinet | 1366x768 | fail | F-001 | 2 |
| New cabinet: a STEP solid far too small for an enclosure is refused in words, not silently dropped (2059-new-cabinet-tiny-step-refused) | Cabinet | 1920x1080 | fail | F-002 | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Cabinet | 1366x768 | `too small for an enclosure` not on screen | shots/2059-new-cabinet-tiny-step-refused-1366x768-01-finding-1.png |
| F-002 | S3 | Cabinet | 1920x1080 | `too small for an enclosure` not on screen | shots/2059-new-cabinet-tiny-step-refused-1920x1080-01-finding-2.png |

### F-001 S3 `too small for an enclosure` not on screen

Scenario `2059-new-cabinet-tiny-step-refused` at 1366x768. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+n`
3. `wait 20`
4. `click_text Cabinet #1`
5. `wait 20`
6. `click_text "New cabinet..." Button`
7. `wait 10`
8. `answer_dialog qa/fixtures/enclosure-parts.json`
9. `click_text "Choose file…" Button`
10. `wait 10`
11. `answer_dialog qa/fixtures/enclosure-step/tiny-0.6x1.8x0.5.stp`
12. `click_text "Choose file…" Button`
13. `wait 30`
14. `expect "too small for an enclosure"`

- Expected: a control or text containing `too small for an enclosure`
- Saw: not found in the widget tree


### F-002 S3 `too small for an enclosure` not on screen

Scenario `2059-new-cabinet-tiny-step-refused` at 1920x1080. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+n`
3. `wait 20`
4. `click_text Cabinet #1`
5. `wait 20`
6. `click_text "New cabinet..." Button`
7. `wait 10`
8. `answer_dialog qa/fixtures/enclosure-parts.json`
9. `click_text "Choose file…" Button`
10. `wait 10`
11. `answer_dialog qa/fixtures/enclosure-step/tiny-0.6x1.8x0.5.stp`
12. `click_text "Choose file…" Button`
13. `wait 30`
14. `expect "too small for an enclosure"`

- Expected: a control or text containing `too small for an enclosure`
- Saw: not found in the widget tree


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
