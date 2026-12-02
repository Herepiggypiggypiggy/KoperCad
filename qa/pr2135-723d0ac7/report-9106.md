# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 4 passed, 0 failed; 3 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target2/debug/kopercad`, built 1796146631 (unix time), source at git 18009b53ee.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Calculations: Panel SCCR names the components and the short-circuit lines say planning value (91060-calculations-panel-sccr-and-badges) | Check | 1366x768 | pass | F-001 | 3 |
| Calculations: Panel SCCR names the components and the short-circuit lines say planning value (91060-calculations-panel-sccr-and-badges) | Check | 1920x1080 | pass | F-002 | 3 |
| Protection: a gG fuse drawn from an estimated melting energy is tagged (estimate), also in Selectivity (91061-protection-gg-says-estimate) | Check | 1366x768 | pass | - | 2 |
| Protection: a gG fuse drawn from an estimated melting energy is tagged (estimate), also in Selectivity (91061-protection-gg-says-estimate) | Check | 1920x1080 | pass | F-003 | 3 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Check | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/91060-calculations-panel-sccr-and-badges-1366x768-03-finding-1.png |
| F-002 | S4 | Check | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/91060-calculations-panel-sccr-and-badges-1920x1080-03-finding-2.png |
| F-003 | S4 | Check | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/91061-protection-gg-says-estimate-1920x1080-03-finding-3.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `91060-calculations-panel-sccr-and-badges` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/chk-sccr-three.novo`
2. `wait 25`
3. `key ctrl+k`
4. `wait 3`
5. `text Calculations`
6. `wait 3`
7. `key Enter`
8. `wait 15`
9. `shot circuits`
10. `expect "planning value"`
11. `click_text "Panel SCCR"`
12. `wait 6`
13. `shot panel`
14. `expect "Panel SCCR"`
15. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '3D' over 'Close window'

![F-001](shots/91060-calculations-panel-sccr-and-badges-1366x768-03-finding-1.png)

### F-002 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `91060-calculations-panel-sccr-and-badges` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/chk-sccr-three.novo`
2. `wait 25`
3. `key ctrl+k`
4. `wait 3`
5. `text Calculations`
6. `wait 3`
7. `key Enter`
8. `wait 15`
9. `shot circuits`
10. `expect "planning value"`
11. `click_text "Panel SCCR"`
12. `wait 6`
13. `shot panel`
14. `expect "Panel SCCR"`
15. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'File them' over 'Circuits'; 'Not now' over 'Motor starters'

![F-002](shots/91060-calculations-panel-sccr-and-badges-1920x1080-03-finding-2.png)

### F-003 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `91061-protection-gg-says-estimate` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/chk-gg-selectivity.novo`
2. `wait 25`
3. `key ctrl+k`
4. `wait 3`
5. `text Protection: curves`
6. `wait 3`
7. `key Enter`
8. `wait 15`
9. `shot curves`
10. `expect "(estimate)"`
11. `click_text "Selectivity"`
12. `wait 6`
13. `shot selectivity`
14. `expect "(estimate)"`
15. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Cables (0)' over 'What this assumes'

![F-003](shots/91061-protection-gg-says-estimate-1920x1080-03-finding-3.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
