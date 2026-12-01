# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 1 run(s): 0 passed, 1 failed; 2 finding(s) (1 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796101453 (unix time), source at git 1626a01988.

App: 1920.0x1080.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Cross-cabinet run: the Run card names the other cabinet (1920x1080) (56-cable-cross-cabinet-1920) | 3D | 1920x1080 | fail | F-001, F-002 | 5 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | 3D | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/56-cable-cross-cabinet-1920-1920x1080-02-finding-1.png |
| F-002 | S3 | 3D | 1920x1080 | `other end is in` not on screen | shots/56-cable-cross-cabinet-1920-1920x1080-04-finding-2.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `56-cable-cross-cabinet-1920` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cable-cross.novo`
2. `wait 20`
3. `resize 1920 1080`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `key ctrl+k`
8. `wait 3`
9. `text wire runs`
10. `wait 4`
11. `key Enter`
12. `wait 40`
13. `shot list`
14. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '11   610 mm' over 'Not drawn (12)'

![F-001](shots/56-cable-cross-cabinet-1920-1920x1080-02-finding-1.png)

### F-002 S3 `other end is in` not on screen

Scenario `56-cable-cross-cabinet-1920` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cable-cross.novo`
2. `wait 20`
3. `resize 1920 1080`
4. `wait 10`
5. `click_text 3D`
6. `wait 40`
7. `key ctrl+k`
8. `wait 3`
9. `text wire runs`
10. `wait 4`
11. `key Enter`
12. `wait 40`
13. `shot list`
14. `check_layout`
15. `scroll 1760 400 -300`
16. `scroll 1760 400 -300`
17. `wait 5`
18. `click_text "12   358 mm"`
19. `wait 60`
20. `shot card-top`
21. `expect "other end is in"`

- Expected: a control or text containing `other end is in`
- Saw: not found in the widget tree

![F-002](shots/56-cable-cross-cabinet-1920-1920x1080-04-finding-2.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
