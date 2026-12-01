# KoperCAD QA run

Platform linux, window sizes 1366x768. 1 run(s): 1 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/kopercad/target/debug/kopercad`, built 1796099517 (unix time), source at git 966b5aeb9e.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Cabinet: Spread across moves the middle device, Spread down on rails is refused in words (7672-cabinet-spread-three-1366x768) | Cabinet | 1366x768 | pass | F-001 | 4 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Cabinet | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/7672-cabinet-spread-three-1366x768-1366x768-03-finding-1.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `7672-cabinet-spread-three-1366x768` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-lesson.novo`
2. `wait 30`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click 628 185`
6. `wait 10`
7. `click 628 327 shift`
8. `wait 10`
9. `click 700 185 shift`
10. `wait 10`
11. `move 300 600`
12. `wait 5`
13. `expect "3 selected"`
14. `shot before`
15. `click_text "Spread across"`
16. `wait 15`
17. `move 300 600`
18. `wait 5`
19. `expect_not "not lined up yet"`
20. `shot spread-across`
21. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '▶ Heat not run' over 'Remove from plate'

![F-001](shots/7672-cabinet-spread-three-1366x768-1366x768-03-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
