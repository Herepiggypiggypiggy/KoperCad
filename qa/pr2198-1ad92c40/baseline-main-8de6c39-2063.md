# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 0 passed, 2 failed; 6 finding(s) (6 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796210770 (unix time), source at git 8de6c39a46.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Heat: a heat-up after the solver run does not replace the saved result (2063-heat-saved-result-is-the-solver-run) | Heat | 1366x768 | fail | F-001, F-002, F-003 | 5 |
| Heat: a heat-up after the solver run does not replace the saved result (2063-heat-saved-result-is-the-solver-run) | Heat | 1920x1080 | fail | F-004, F-005, F-006 | 5 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Heat | 1366x768 | `9 K over its air limit` not on screen | shots/2063-heat-saved-result-is-the-solver-run-1366x768-02-finding-1.png |
| F-002 | S3 | Heat | 1366x768 | `1 K over its air limit.` is on screen | shots/2063-heat-saved-result-is-the-solver-run-1366x768-03-finding-2.png |
| F-003 | S3 | Heat | 1366x768 | `=A1+CAB1-T1 reaches` is on screen | shots/2063-heat-saved-result-is-the-solver-run-1366x768-04-finding-3.png |
| F-004 | S3 | Heat | 1920x1080 | `9 K over its air limit` not on screen | shots/2063-heat-saved-result-is-the-solver-run-1920x1080-02-finding-4.png |
| F-005 | S3 | Heat | 1920x1080 | `1 K over its air limit.` is on screen | shots/2063-heat-saved-result-is-the-solver-run-1920x1080-03-finding-5.png |
| F-006 | S3 | Heat | 1920x1080 | `=A1+CAB1-T1 reaches` is on screen | shots/2063-heat-saved-result-is-the-solver-run-1920x1080-04-finding-6.png |

### F-001 S3 `9 K over its air limit` not on screen

Scenario `2063-heat-saved-result-is-the-solver-run` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 30`
3. `click_text 3D #1`
4. `wait 30`
5. `key ctrl+k`
6. `wait 4`
7. `text switch heat on`
8. `wait 6`
9. `key Enter`
10. `wait 5`
11. `try click_text Cancel`
12. `wait 10`
13. `click_text Auto #1`
14. `wait 10`
15. `wait 30`
16. `try click_text Cancel`
17. `wait 30`
18. `try click_text Cancel`
19. `wait 20`
20. `click_text "Settings for the next run"`
21. `wait 10`
22. `click_text Quick`
23. `wait 10`
24. `click_text Simulate #2`
25. `wait_s 100`
26. `expect "Heat done"`
27. `click_text Heat-up`
28. `wait_s 60`
29. `shot after-heat-up`
30. `answer_dialog ~/Documents/KoperCAD/heat-saved-solver.kopercad`
31. `key ctrl+shift+s`
32. `wait 20`
33. `expect_file ~/Documents/KoperCAD/heat-saved-solver.kopercad 4000`
34. `open ~/Documents/KoperCAD/heat-saved-solver.kopercad`
35. `wait 20`
36. `click_text 3D #1`
37. `wait 30`
38. `key ctrl+k`
39. `wait 4`
40. `text show or hide heat`
41. `wait 6`
42. `key Enter`
43. `wait 5`
44. `try click_text Cancel`
45. `wait 10`
46. `expect "Saved result"`
47. `expect "T1 reaches"`
48. `expect "9 K over its air limit"`

- Expected: a control or text containing `9 K over its air limit`
- Saw: not found in the widget tree


### F-002 S3 `1 K over its air limit.` is on screen

Scenario `2063-heat-saved-result-is-the-solver-run` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 30`
3. `click_text 3D #1`
4. `wait 30`
5. `key ctrl+k`
6. `wait 4`
7. `text switch heat on`
8. `wait 6`
9. `key Enter`
10. `wait 5`
11. `try click_text Cancel`
12. `wait 10`
13. `click_text Auto #1`
14. `wait 10`
15. `wait 30`
16. `try click_text Cancel`
17. `wait 30`
18. `try click_text Cancel`
19. `wait 20`
20. `click_text "Settings for the next run"`
21. `wait 10`
22. `click_text Quick`
23. `wait 10`
24. `click_text Simulate #2`
25. `wait_s 100`
26. `expect "Heat done"`
27. `click_text Heat-up`
28. `wait_s 60`
29. `shot after-heat-up`
30. `answer_dialog ~/Documents/KoperCAD/heat-saved-solver.kopercad`
31. `key ctrl+shift+s`
32. `wait 20`
33. `expect_file ~/Documents/KoperCAD/heat-saved-solver.kopercad 4000`
34. `open ~/Documents/KoperCAD/heat-saved-solver.kopercad`
35. `wait 20`
36. `click_text 3D #1`
37. `wait 30`
38. `key ctrl+k`
39. `wait 4`
40. `text show or hide heat`
41. `wait 6`
42. `key Enter`
43. `wait 5`
44. `try click_text Cancel`
45. `wait 10`
46. `expect "Saved result"`
47. `expect "T1 reaches"`
48. `expect "9 K over its air limit"`
49. `expect_not "1 K over its air limit."`

- Expected: nothing containing `1 K over its air limit.`
- Saw: found in the widget tree


### F-003 S3 `=A1+CAB1-T1 reaches` is on screen

Scenario `2063-heat-saved-result-is-the-solver-run` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 30`
3. `click_text 3D #1`
4. `wait 30`
5. `key ctrl+k`
6. `wait 4`
7. `text switch heat on`
8. `wait 6`
9. `key Enter`
10. `wait 5`
11. `try click_text Cancel`
12. `wait 10`
13. `click_text Auto #1`
14. `wait 10`
15. `wait 30`
16. `try click_text Cancel`
17. `wait 30`
18. `try click_text Cancel`
19. `wait 20`
20. `click_text "Settings for the next run"`
21. `wait 10`
22. `click_text Quick`
23. `wait 10`
24. `click_text Simulate #2`
25. `wait_s 100`
26. `expect "Heat done"`
27. `click_text Heat-up`
28. `wait_s 60`
29. `shot after-heat-up`
30. `answer_dialog ~/Documents/KoperCAD/heat-saved-solver.kopercad`
31. `key ctrl+shift+s`
32. `wait 20`
33. `expect_file ~/Documents/KoperCAD/heat-saved-solver.kopercad 4000`
34. `open ~/Documents/KoperCAD/heat-saved-solver.kopercad`
35. `wait 20`
36. `click_text 3D #1`
37. `wait 30`
38. `key ctrl+k`
39. `wait 4`
40. `text show or hide heat`
41. `wait 6`
42. `key Enter`
43. `wait 5`
44. `try click_text Cancel`
45. `wait 10`
46. `expect "Saved result"`
47. `expect "T1 reaches"`
48. `expect "9 K over its air limit"`
49. `expect_not "1 K over its air limit."`
50. `expect_not "=A1+CAB1-T1 reaches"`

- Expected: nothing containing `=A1+CAB1-T1 reaches`
- Saw: found in the widget tree


### F-004 S3 `9 K over its air limit` not on screen

Scenario `2063-heat-saved-result-is-the-solver-run` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 30`
3. `click_text 3D #1`
4. `wait 30`
5. `key ctrl+k`
6. `wait 4`
7. `text switch heat on`
8. `wait 6`
9. `key Enter`
10. `wait 5`
11. `try click_text Cancel`
12. `wait 10`
13. `click_text Auto #1`
14. `wait 10`
15. `wait 30`
16. `try click_text Cancel`
17. `wait 30`
18. `try click_text Cancel`
19. `wait 20`
20. `click_text "Settings for the next run"`
21. `wait 10`
22. `click_text Quick`
23. `wait 10`
24. `click_text Simulate #2`
25. `wait_s 100`
26. `expect "Heat done"`
27. `click_text Heat-up`
28. `wait_s 60`
29. `shot after-heat-up`
30. `answer_dialog ~/Documents/KoperCAD/heat-saved-solver.kopercad`
31. `key ctrl+shift+s`
32. `wait 20`
33. `expect_file ~/Documents/KoperCAD/heat-saved-solver.kopercad 4000`
34. `open ~/Documents/KoperCAD/heat-saved-solver.kopercad`
35. `wait 20`
36. `click_text 3D #1`
37. `wait 30`
38. `key ctrl+k`
39. `wait 4`
40. `text show or hide heat`
41. `wait 6`
42. `key Enter`
43. `wait 5`
44. `try click_text Cancel`
45. `wait 10`
46. `expect "Saved result"`
47. `expect "T1 reaches"`
48. `expect "9 K over its air limit"`

- Expected: a control or text containing `9 K over its air limit`
- Saw: not found in the widget tree


### F-005 S3 `1 K over its air limit.` is on screen

Scenario `2063-heat-saved-result-is-the-solver-run` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 30`
3. `click_text 3D #1`
4. `wait 30`
5. `key ctrl+k`
6. `wait 4`
7. `text switch heat on`
8. `wait 6`
9. `key Enter`
10. `wait 5`
11. `try click_text Cancel`
12. `wait 10`
13. `click_text Auto #1`
14. `wait 10`
15. `wait 30`
16. `try click_text Cancel`
17. `wait 30`
18. `try click_text Cancel`
19. `wait 20`
20. `click_text "Settings for the next run"`
21. `wait 10`
22. `click_text Quick`
23. `wait 10`
24. `click_text Simulate #2`
25. `wait_s 100`
26. `expect "Heat done"`
27. `click_text Heat-up`
28. `wait_s 60`
29. `shot after-heat-up`
30. `answer_dialog ~/Documents/KoperCAD/heat-saved-solver.kopercad`
31. `key ctrl+shift+s`
32. `wait 20`
33. `expect_file ~/Documents/KoperCAD/heat-saved-solver.kopercad 4000`
34. `open ~/Documents/KoperCAD/heat-saved-solver.kopercad`
35. `wait 20`
36. `click_text 3D #1`
37. `wait 30`
38. `key ctrl+k`
39. `wait 4`
40. `text show or hide heat`
41. `wait 6`
42. `key Enter`
43. `wait 5`
44. `try click_text Cancel`
45. `wait 10`
46. `expect "Saved result"`
47. `expect "T1 reaches"`
48. `expect "9 K over its air limit"`
49. `expect_not "1 K over its air limit."`

- Expected: nothing containing `1 K over its air limit.`
- Saw: found in the widget tree


### F-006 S3 `=A1+CAB1-T1 reaches` is on screen

Scenario `2063-heat-saved-result-is-the-solver-run` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 30`
3. `click_text 3D #1`
4. `wait 30`
5. `key ctrl+k`
6. `wait 4`
7. `text switch heat on`
8. `wait 6`
9. `key Enter`
10. `wait 5`
11. `try click_text Cancel`
12. `wait 10`
13. `click_text Auto #1`
14. `wait 10`
15. `wait 30`
16. `try click_text Cancel`
17. `wait 30`
18. `try click_text Cancel`
19. `wait 20`
20. `click_text "Settings for the next run"`
21. `wait 10`
22. `click_text Quick`
23. `wait 10`
24. `click_text Simulate #2`
25. `wait_s 100`
26. `expect "Heat done"`
27. `click_text Heat-up`
28. `wait_s 60`
29. `shot after-heat-up`
30. `answer_dialog ~/Documents/KoperCAD/heat-saved-solver.kopercad`
31. `key ctrl+shift+s`
32. `wait 20`
33. `expect_file ~/Documents/KoperCAD/heat-saved-solver.kopercad 4000`
34. `open ~/Documents/KoperCAD/heat-saved-solver.kopercad`
35. `wait 20`
36. `click_text 3D #1`
37. `wait 30`
38. `key ctrl+k`
39. `wait 4`
40. `text show or hide heat`
41. `wait 6`
42. `key Enter`
43. `wait 5`
44. `try click_text Cancel`
45. `wait 10`
46. `expect "Saved result"`
47. `expect "T1 reaches"`
48. `expect "9 K over its air limit"`
49. `expect_not "1 K over its air limit."`
50. `expect_not "=A1+CAB1-T1 reaches"`

- Expected: nothing containing `=A1+CAB1-T1 reaches`
- Saw: found in the widget tree


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
