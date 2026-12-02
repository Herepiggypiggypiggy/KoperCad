# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 3 run(s): 2 passed, 1 failed; 1 finding(s) (1 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796219965 (unix time), source at git b1ef7ab762.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| 3D Heat: add a fan inside the cabinet, the Fans inside section shows the row and the model label (1860-3d-fans-inside) | 3D | 1366x768 | pass | - | 2 |
| 3D Heat: door seal leaks and a dusty filter mat on a grille (1860-heat-door-seal-filter-mat) | 3D | 1920x1080 | fail | F-001 | 4 |
| 3D Heat: add a fan inside the cabinet, the Fans inside section shows the row and the model label (1860b-3d-fans-inside-1920) | 3D | 1920x1080 | pass | - | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | 3D | 1920x1080 | step failed: click_text "G4 coarse mat" | shots/1860-heat-door-seal-filter-mat-1920x1080-04-finding-1.png |

### F-001 S3 step failed: click_text "G4 coarse mat"

Scenario `1860-heat-door-seal-filter-mat` at 1920x1080. Kind: step.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text 3D #1`
4. `wait 30`
5. `click_text Heat #1`
6. `wait 20`
7. `expect "Door seal"`
8. `click_text "Leaks"`
9. `wait 10`
10. `expect "Leaks about"`
11. `expect "(model)"`
12. `shot door-seal-on`
13. `click_text "Add opening"`
14. `wait 10`
15. `click_text "Grille, high on the right wall"`
16. `wait 20`
17. `move 170 560`
18. `scroll 170 560 -300`
19. `wait 10`
20. `expect "Filter mat"`
21. `shot grille-added`
22. `wait 40`
23. `click_text "None"`
24. `wait 5`
25. `shot filter-menu`
26. `wait 5`
27. `click_text "G4 coarse mat"`

- Expected: the step runs
- Saw: no enabled widget labelled `G4 coarse mat` (match 1)



Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
