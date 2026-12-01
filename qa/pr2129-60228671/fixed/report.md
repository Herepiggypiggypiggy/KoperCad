# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796145418 (unix time), source at git 6022867121.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Place rules: Edit as text with partial or empty text keeps the other values, é keeps focus (187101-place-rules-text-partial-keeps-values) | Cabinet | 1366x768 | pass | - | 4 |
| Place rules: Edit as text with partial or empty text keeps the other values, é keeps focus (187101-place-rules-text-partial-keeps-values) | Cabinet | 1920x1080 | pass | F-001 | 5 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Cabinet | 1920x1080 | 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/187101-place-rules-text-partial-keeps-values-1920x1080-05-finding-1.png |

### F-001 S4 4 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `187101-place-rules-text-partial-keeps-values` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-unplaced-plate.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Rules"`
6. `wait 10`
7. `scroll 1150 450 -2500`
8. `scroll 1700 600 -2500`
9. `wait_s 1`
10. `click_text "Edit as text"`
11. `wait 10`
12. `scroll 1150 450 -2500`
13. `scroll 1700 600 -2500`
14. `wait_s 1`
15. `shot text-open`
16. `click_text "row_gap"`
17. `key ctrl+a`
18. `text gap 5`
19. `wait 10`
20. `shot partial-text`
21. `expect "From a power loss of"`
22. `expect "Circuit breakers"`
23. `key ctrl+a`
24. `key Delete`
25. `wait 10`
26. `shot emptied-box`
27. `expect "From a power loss of"`
28. `expect "Circuit breakers"`
29. `text rule é zone=top`
30. `wait 10`
31. `shot e-acute-typed`
32. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Search or run Ctrl+K' over 'Top'; 'Search or run Ctrl+K' over 'Middle'; 'Search or run Ctrl+K' over 'Bottom'; '  More' over 'Power'

![F-001](shots/187101-place-rules-text-partial-keeps-values-1920x1080-05-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
