# KoperCAD QA run

Platform linux, window sizes 1920x1080. 2 run(s): 2 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/s4/app-h`, built 1796216342 (unix time), source at git c3d11292c0.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Parts database import records the file it came from (187701-eod-import-records-its-file) | Parts | 1366x768 | pass | - | 1 |
| Parts database import records the file it came from (187701-eod-import-records-its-file) | Parts | 1920x1080 | pass | F-001 | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Parts | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/187701-eod-import-records-its-file-1920x1080-02-finding-1.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `187701-eod-import-records-its-file` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `answer_dialog qa/fixtures/parts/invented-articles.eod`
4. `click_text File`
5. `wait 4`
6. `click_text "Import..."`
7. `wait 4`
8. `text "cad parts"`
9. `wait 4`
10. `click_text "Import CAD parts export"`
11. `wait 2`
12. `click_text "Import" Button #1`
13. `wait 40`
14. `click_text "Add to catalog"`
15. `wait 20`
16. `key ctrl+k`
17. `text parts`
18. `wait 10`
19. `key Return`
20. `wait 20`
21. `click_text "Review"`
22. `wait 15`
23. `shot review-queue`
24. `expect "invented-articles.eod"`
25. `expect_not "unknown file"`
26. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Review (4)'

![F-001](shots/187701-eod-import-records-its-file-1920x1080-02-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
