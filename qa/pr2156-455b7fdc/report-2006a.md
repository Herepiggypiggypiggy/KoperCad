# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 1 run(s): 1 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796167957 (unix time), source at git 455b7fdc54.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Size the enclosure: Use enclosure stores the inside size, and Power loss missing rows (2006a-size-use-enclosure-loss) | Cabinet | 1366x768 | pass | F-001 | 5 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Cabinet | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/2006a-size-use-enclosure-loss-1366x768-05-finding-1.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `2006a-size-use-enclosure-loss` at 1366x768. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-no-loss-data.novo`
2. `wait 20`
3. `click_text Cabinet #1`
4. `wait 30`
5. `click_text "Size enclosure"`
6. `wait 20`
7. `scroll 1200 200 -300`
8. `wait 10`
9. `shot loss-rows`
10. `scroll 1200 200 -600`
11. `wait 10`
12. `click_text "Enclosures..."`
13. `wait 10`
14. `answer_dialog qa/fixtures/enclosures-pr2006.csv`
15. `click_text "Import CSV..."`
16. `wait 20`
17. `key Escape`
18. `wait 10`
19. `shot size-use-enclosure`
20. `scroll 1200 200 600`
21. `wait 10`
22. `shot size-use-enclosure-top`
23. `expect "Power loss missing"`
24. `scroll 1200 200 -150`
25. `wait 10`
26. `click_text "Use Box 1000x1500"`
27. `wait 20`
28. `shot use-enclosure-clicked`
29. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '▶ Heat not run' over 'Lesson: Where it gets hot, and how big t...'


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
