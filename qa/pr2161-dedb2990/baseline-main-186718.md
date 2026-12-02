# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 1 run(s): 0 passed, 1 failed; 1 finding(s) (1 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796170165 (unix time), source at git 1f45c43c32.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Parts: typing starts in the search box; New part refuses a negative size (186718-parts-new-part-check-and-focus) | Parts | 1366x768 | fail | F-001 | 4 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Parts | 1366x768 | `must be a positive number` not on screen | shots/186718-parts-new-part-check-and-focus-1366x768-04-finding-1.png |

### F-001 S3 `must be a positive number` not on screen

Scenario `186718-parts-new-part-check-and-focus` at 1366x768. Kind: expect.

Steps:

1. `fresh`
2. `click_text "New project"`
3. `wait 20`
4. `key ctrl+k`
5. `text parts`
6. `wait 8`
7. `key Return`
8. `wait 20`
9. `text 3RT2016`
10. `wait 12`
11. `shot search-focused-on-open`
12. `check_layout`
13. `key Escape`
14. `wait 6`
15. `click 467 176`
16. `wait 10`
17. `shot new-part-form`
18. `click 288 258`
19. `text Acme`
20. `click 288 285`
21. `text X-1`
22. `click 288 393`
23. `text -5`
24. `click 288 420`
25. `text 10`
26. `click 288 447`
27. `text 10`
28. `wait 6`
29. `click_text "Save to my catalog"`
30. `wait 10`
31. `click 58 555`
32. `wait 8`
33. `shot new-part-refused`
34. `expect "must be a positive number"`

- Expected: a control or text containing `must be a positive number`
- Saw: not found in the widget tree


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
