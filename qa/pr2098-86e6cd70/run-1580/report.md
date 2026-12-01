# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/kopercad/target/debug/kopercad`, built 1796127703 (unix time), source at git 86e6cd70a7.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Controller import wizard: library table, then a bad pasted table shows what is left out and what to check (1580-controller-import-wizard) | Import | 1366x768 | pass | - | 3 |
| Controller import wizard: library table, then a bad pasted table shows what is left out and what to check (1580-controller-import-wizard) | Import | 1920x1080 | pass | F-001 | 4 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Import | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1580-controller-import-wizard-1920x1080-04-finding-1.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1580-controller-import-wizard` at 1920x1080. Kind: layout-maybe.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text add-ons`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `answer_dialog target/addons/controllers-0.2.0.kcaddon`
10. `click_text "Install from file..."`
11. `wait 10`
12. `click_text "I trust this file"`
13. `wait 4`
14. `click_text "Install" Button`
15. `wait 12`
16. `key Escape`
17. `wait 4`
18. `key ctrl+k`
19. `text import controller`
20. `wait 5`
21. `key Enter`
22. `wait 10`
23. `expect "Controller profile from an I/O table"`
24. `expect "Nothing would be created yet"`
25. `shot wizard-empty`
26. `click_text "Generic library"`
27. `wait 5`
28. `click_text "Radio, 3 motions, 2-step"`
29. `wait 10`
30. `expect "Would create the radio controller"`
31. `expect "HOIST_UP_SLOW"`
32. `expect "common COM"`
33. `expect "16 rows: scroll the preview below"`
34. `expect_enabled "Save profile"`
35. `expect_enabled "Close"`
36. `shot library-radio`
37. `check_layout`
38. `fresh`
39. `click_text "New project"`
40. `wait 20`
41. `key ctrl+k`
42. `wait 6`
43. `text add-ons`
44. `wait 8`
45. `key Enter`
46. `wait 10`
47. `answer_dialog target/addons/controllers-0.2.0.kcaddon`
48. `click_text "Install from file..."`
49. `wait 10`
50. `click_text "I trust this file"`
51. `wait 4`
52. `click_text "Install" Button`
53. `wait 12`
54. `key Escape`
55. `wait 4`
56. `key ctrl+k`
57. `text import controller`
58. `wait 5`
59. `key Enter`
60. `wait 10`
61. `text Terminal;Function;Step`
62. `key Enter`
63. `text 1;Hoist up/down;1`
64. `key Enter`
65. `text 2;Hoist up;1`
66. `key Enter`
67. `text 2;Hoist down;1`
68. `key Enter`
69. `text 3;Frobnicate`
70. `wait 10`
71. `expect "to check"`
72. `expect "with 1 control and 2 signals"`
73. `expect "left out: names both directions"`
74. `expect "Terminal 2 is used for"`
75. `shot bad-table`
76. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Motions need main/start' over 'Copy'

![F-001](shots/1580-controller-import-wizard-1920x1080-04-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
