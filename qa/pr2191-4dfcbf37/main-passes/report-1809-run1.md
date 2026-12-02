# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 1 run(s): 1 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796207902 (unix time), source at git 697473b245.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Crane simulation example: opens from Templates and examples, the radio moves hoist, bridge and crab through the drawn circuit (1809-crane-sim-example) | Simulate | 1366x768 | pass | F-001 | 15 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Simulate | 1366x768 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1809-crane-sim-example-1366x768-15-finding-1.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1809-crane-sim-example` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `click_text File #1`
4. `wait 6`
5. `click_text "Templates and examples..."`
6. `wait 10`
7. `text crane`
8. `wait 8`
9. `shot centre-search-crane`
10. `expect "Open crane sim example"`
11. `click_text "Open crane sim example"`
12. `wait 6`
13. `shot tile-picked`
14. `expect "A crane you can run"`
15. `click_text "Open"`
16. `wait 60`
17. `shot example-open`
18. `expect "Overhead cran"`
19. `key shift+l`
20. `wait 20`
21. `click_text "Controller…"`
22. `wait 20`
23. `key ctrl+k`
24. `wait 3`
25. `text Simulate hoist run`
26. `wait 4`
27. `key Enter`
28. `wait 20`
29. `drag 1000 100 480 100`
30. `wait 10`
31. `click_text "Start"`
32. `wait 20`
33. `expect "Hoists in this project: =CRN+FLD-M11"`
34. `shot controller-bound`
35. `click 528 387`
36. `wait 10`
37. `expect "Signals (2 of 15 high)"`
38. `mouse_down 558 524`
39. `wait 150`
40. `expect "fine"`
41. `expect "brake open"`
42. `shot hoist-fine-rising`
43. `mouse_up 558 524`
44. `wait 10`
45. `mouse_down 558 554`
46. `wait 150`
47. `expect "coarse"`
48. `shot hoist-coarse-rising`
49. `mouse_up 558 554`
50. `wait 150`
51. `expect "0 rpm"`
52. `shot hoist-stopped`
53. `click 856 100`
54. `wait 6`
55. `key ctrl+k`
56. `wait 3`
57. `text Simulate drive run`
58. `wait 4`
59. `key Enter`
60. `wait 20`
61. `drag 1070 100 480 100`
62. `wait 10`
63. `click_text "Start"`
64. `wait 20`
65. `expect "=CRN+FLD-M21, =CRN+FLD-M22"`
66. `shot drive-run-started`
67. `mouse_down 1065 636`
68. `wait 200`
69. `shot bridge-forward-slow`
70. `mouse_up 1065 636`
71. `wait 10`
72. `mouse_down 1065 666`
73. `wait 200`
74. `expect "Hz"`
75. `shot bridge-forward-fast`
76. `mouse_up 1065 666`
77. `wait 200`
78. `scroll 1150 500 -400`
79. `wait 10`
80. `shot controller-scrolled`
81. `mouse_down 1185 378`
82. `wait 200`
83. `expect "Hz"`
84. `shot crab-right-fast`
85. `mouse_up 1185 378`
86. `wait 100`
87. `click 743 100`
88. `wait 6`
89. `key ctrl+k`
90. `wait 3`
91. `text Hoist in 3D`
92. `wait 4`
93. `key Enter`
94. `wait 40`
95. `expect "Hoist in 3D"`
96. `drag 800 119 300 119`
97. `wait 10`
98. `shot hoist-in-3d-before`
99. `mouse_down 1065 236`
100. `wait 200`
101. `shot hoist-in-3d-bridge-moving`
102. `mouse_up 1065 236`
103. `wait 10`
104. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Pop out' over '=CRN+FLD-M22'

![F-001](shots/1809-crane-sim-example-1366x768-15-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
