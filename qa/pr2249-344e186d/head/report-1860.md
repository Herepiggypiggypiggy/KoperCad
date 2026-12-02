# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 1 run(s): 1 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796223375 (unix time), source at git 344e186d96.

App: 1920.0x1080.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| 3D Heat: door seal leaks and a dusty filter mat on a grille (1860-heat-door-seal-filter-mat) | 3D | 1920x1080 | pass | F-001 | 7 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | 3D | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1860-heat-door-seal-filter-mat-1920x1080-06-finding-1.png |

### F-001 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1860-heat-door-seal-filter-mat` at 1920x1080. Kind: layout-maybe.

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
23. `scroll 170 560 120`
24. `wait 40`
25. `click_text "None"`
26. `wait 5`
27. `shot filter-menu`
28. `wait 5`
29. `click_text "G4 coarse mat"`
30. `wait 10`
31. `expect "Dust on it"`
32. `expect "clean"`
33. `shot filter-new`
34. `click_text "0 %"`
35. `key ctrl+a`
36. `text 100`
37. `key Enter`
38. `wait 10`
39. `expect "change it"`
40. `shot filter-due`
41. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Labels' over 'Add opening'; 'Probe' over 'Add opening'; 'Hot spots' over 'Undo'



Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
