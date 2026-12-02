# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/tgt/debug/kopercad`, built 1796222789 (unix time), source at git 3e8a4d555a.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| 3D heat: Faces menu switches single surfaces and the inside or outside of the walls, walls get their own scale (2230-3d-heat-faces-menu) | Heat | 1366x768 | pass | F-001 | 7 |
| 3D heat: Faces menu switches single surfaces and the inside or outside of the walls, walls get their own scale (2230-3d-heat-faces-menu) | Heat | 1920x1080 | pass | - | 6 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Heat | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/2230-3d-heat-faces-menu-1366x768-07-finding-1.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `2230-3d-heat-faces-menu` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text File #1`
4. `wait 6`
5. `click_text "Templates and examples..."`
6. `wait 10`
7. `text crane`
8. `wait 8`
9. `click_text "Open crane sim example"`
10. `wait 6`
11. `click_text "Open"`
12. `wait 60`
13. `click_text Cabinet #1`
14. `wait 20`
15. `key ctrl+k`
16. `wait 3`
17. `text Simulate heat of the cabinet`
18. `wait 4`
19. `key Enter`
20. `wait 60`
21. `wait_s 90`
22. `click_text 3D #1`
23. `wait 40`
24. `wait_s 30`
25. `expect "Faces"`
26. `expect "Walls inside"`
27. `shot own-scale-inside`
28. `click_text Faces`
29. `wait 6`
30. `expect "Plate rear"`
31. `expect "Left wall"`
32. `expect "Outside"`
33. `expect "Own wall scale"`
34. `shot faces-menu`
35. `click_text "Outside"`
36. `wait 10`
37. `expect "Walls outside"`
38. `shot outside`
39. `click_text Faces`
40. `wait 4`
41. `click_text "Own wall scale"`
42. `wait 10`
43. `shot outside-shared-scale`
44. `expect_shots_differ outside outside-shared-scale 1`
45. `click_text Faces`
46. `wait 4`
47. `click_text "Own wall scale"`
48. `wait 6`
49. `click_text Faces`
50. `wait 4`
51. `click_text "Left wall"`
52. `wait 10`
53. `shot left-off`
54. `expect_shots_differ outside left-off 1`
55. `click_text Faces`
56. `wait 4`
57. `click_text "Look at rear"`
58. `wait 20`
59. `shot rear-view`
60. `expect_shots_differ left-off rear-view 1`
61. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Off' over ''

![F-001](shots/2230-3d-heat-faces-menu-1366x768-07-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
