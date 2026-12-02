# KoperCAD QA run

Platform linux, window sizes 1920x1080. 2 run(s): 2 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/s4/app-c`, built 1796214233 (unix time), source at git 3f384d988a.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| A user catalog with one unreadable part says which part (187501-catalog-error-names-the-bad-part) | Parts | 1366x768 | pass | - | 1 |
| A user catalog with one unreadable part says which part (187501-catalog-error-names-the-bad-part) | Parts | 1920x1080 | pass | F-001 | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Parts | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/187501-catalog-error-names-the-bad-part-1920x1080-02-finding-1.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `187501-catalog-error-names-the-bad-part` at 1920x1080. Kind: layout-maybe.

Steps:

1. `user_catalog qa/fixtures/catalog-one-bad-part.json`
2. `open_starter_example`
3. `wait 20`
4. `key ctrl+k`
5. `text parts`
6. `wait 10`
7. `key Return`
8. `wait 20`
9. `shot parts-window`
10. `expect "WEIRD-2"`
11. `expect "part 2 of 3"`
12. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '' over 'Review'

![F-001](shots/187501-catalog-error-names-the-bad-part-1920x1080-02-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
