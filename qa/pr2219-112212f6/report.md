# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 2 passed, 2 failed; 2 finding(s) (2 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796219964 (unix time), source at git 112212f6ad.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Touch density at 1366x768: the menu words give way so the search field and Help fit (20921-touch-density-top-bar-keeps-help) | Shell | 1366x768 | pass | - | 1 |
| Touch density at 1920x1080: the full search field and Help stay on the top bar (20922-touch-density-top-bar-keeps-help-1920) | Shell | 1920x1080 | pass | - | 1 |
| Menu trim: rows that moved to a rail are gone from View, the rail still has them (725-menu-trim) | Layout | 1366x768 | fail | F-001 | 5 |
| Menu trim: rows that moved to a rail are gone from View, the rail still has them (725-menu-trim) | Layout | 1920x1080 | fail | F-002 | 5 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Layout | 1366x768 | `Section plane` is on screen | shots/725-menu-trim-1366x768-04-finding-1.png |
| F-002 | S3 | Layout | 1920x1080 | `Section plane` is on screen | shots/725-menu-trim-1920x1080-04-finding-2.png |

### F-001 S3 `Section plane` is on screen

Scenario `725-menu-trim` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text View #1`
4. `wait 6`
5. `shot view-menu-trimmed`
6. `click_text "3D ⏵"`
7. `wait 8`
8. `shot view-3d-submenu-trimmed`
9. `click_text "3D views ⏵"`
10. `wait 8`
11. `shot view-3d-views-submenu`
12. `expect "Isometric"`
13. `click_text "3D ⏵"`
14. `wait 8`
15. `expect_not "Spread down"`
16. `expect_not "Align left"`
17. `expect_not "Section plane"`

- Expected: nothing containing `Section plane`
- Saw: found in the widget tree

![F-001](shots/725-menu-trim-1366x768-04-finding-1.png)

### F-002 S3 `Section plane` is on screen

Scenario `725-menu-trim` at 1920x1080. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text View #1`
4. `wait 6`
5. `shot view-menu-trimmed`
6. `click_text "3D ⏵"`
7. `wait 8`
8. `shot view-3d-submenu-trimmed`
9. `click_text "3D views ⏵"`
10. `wait 8`
11. `shot view-3d-views-submenu`
12. `expect "Isometric"`
13. `click_text "3D ⏵"`
14. `wait 8`
15. `expect_not "Spread down"`
16. `expect_not "Align left"`
17. `expect_not "Section plane"`

- Expected: nothing containing `Section plane`
- Saw: found in the widget tree

![F-002](shots/725-menu-trim-1920x1080-04-finding-2.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
