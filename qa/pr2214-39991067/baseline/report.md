# KoperCAD QA run

Platform linux, window sizes 1366x768. 2 run(s): 0 passed, 2 failed; 4 finding(s) (4 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796217541 (unix time), source at git ad13d13230.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Heat: a project with only a heat-up run keeps it, labelled as a 2D heat-up estimate (2065-heat-up-only-project-saves-its-estimate) | Heat | 1366x768 | fail | F-001, F-002 | 4 |
| Heat: a project with only a heat-up run keeps it, labelled as a 2D heat-up estimate (2065-heat-up-only-project-saves-its-estimate) | Heat | 1920x1080 | fail | F-003, F-004 | 4 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Heat | 1366x768 | `Saved result` not on screen | shots/2065-heat-up-only-project-saves-its-estimate-1366x768-02-finding-1.png |
| F-002 | S3 | Heat | 1366x768 | `2D heat-up estimate` not on screen | shots/2065-heat-up-only-project-saves-its-estimate-1366x768-03-finding-2.png |
| F-003 | S3 | Heat | 1920x1080 | `Saved result` not on screen | shots/2065-heat-up-only-project-saves-its-estimate-1920x1080-02-finding-3.png |
| F-004 | S3 | Heat | 1920x1080 | `2D heat-up estimate` not on screen | shots/2065-heat-up-only-project-saves-its-estimate-1920x1080-03-finding-4.png |

### F-001 S3 `Saved result` not on screen

Scenario `2065-heat-up-only-project-saves-its-estimate` at 1366x768. Kind: expect.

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
10. `wait 2`
11. `try click_text Cancel`
12. `wait 10`
13. `click_text Auto #1`
14. `wait 10`
15. `try click_text Cancel`
16. `wait 30`
17. `click_text Heat-up`
18. `wait_s 60`
19. `shot heat-up-only`
20. `answer_dialog ~/Documents/KoperCAD/heat-up-only.kopercad`
21. `key ctrl+shift+s`
22. `wait 20`
23. `expect_file ~/Documents/KoperCAD/heat-up-only.kopercad 4000`
24. `open ~/Documents/KoperCAD/heat-up-only.kopercad`
25. `wait 20`
26. `click_text 3D #1`
27. `wait 30`
28. `key ctrl+k`
29. `wait 4`
30. `text show or hide heat`
31. `wait 6`
32. `key Enter`
33. `wait 5`
34. `try click_text Cancel`
35. `wait 10`
36. `expect "Saved result"`

- Expected: a control or text containing `Saved result`
- Saw: not found in the widget tree



### F-002 S3 `2D heat-up estimate` not on screen

Scenario `2065-heat-up-only-project-saves-its-estimate` at 1366x768. Kind: expect.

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
10. `wait 2`
11. `try click_text Cancel`
12. `wait 10`
13. `click_text Auto #1`
14. `wait 10`
15. `try click_text Cancel`
16. `wait 30`
17. `click_text Heat-up`
18. `wait_s 60`
19. `shot heat-up-only`
20. `answer_dialog ~/Documents/KoperCAD/heat-up-only.kopercad`
21. `key ctrl+shift+s`
22. `wait 20`
23. `expect_file ~/Documents/KoperCAD/heat-up-only.kopercad 4000`
24. `open ~/Documents/KoperCAD/heat-up-only.kopercad`
25. `wait 20`
26. `click_text 3D #1`
27. `wait 30`
28. `key ctrl+k`
29. `wait 4`
30. `text show or hide heat`
31. `wait 6`
32. `key Enter`
33. `wait 5`
34. `try click_text Cancel`
35. `wait 10`
36. `expect "Saved result"`
37. `expect "2D heat-up estimate"`

- Expected: a control or text containing `2D heat-up estimate`
- Saw: not found in the widget tree



### F-003 S3 `Saved result` not on screen

Scenario `2065-heat-up-only-project-saves-its-estimate` at 1920x1080. Kind: expect.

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
10. `wait 2`
11. `try click_text Cancel`
12. `wait 10`
13. `click_text Auto #1`
14. `wait 10`
15. `try click_text Cancel`
16. `wait 30`
17. `click_text Heat-up`
18. `wait_s 60`
19. `shot heat-up-only`
20. `answer_dialog ~/Documents/KoperCAD/heat-up-only.kopercad`
21. `key ctrl+shift+s`
22. `wait 20`
23. `expect_file ~/Documents/KoperCAD/heat-up-only.kopercad 4000`
24. `open ~/Documents/KoperCAD/heat-up-only.kopercad`
25. `wait 20`
26. `click_text 3D #1`
27. `wait 30`
28. `key ctrl+k`
29. `wait 4`
30. `text show or hide heat`
31. `wait 6`
32. `key Enter`
33. `wait 5`
34. `try click_text Cancel`
35. `wait 10`
36. `expect "Saved result"`

- Expected: a control or text containing `Saved result`
- Saw: not found in the widget tree



### F-004 S3 `2D heat-up estimate` not on screen

Scenario `2065-heat-up-only-project-saves-its-estimate` at 1920x1080. Kind: expect.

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
10. `wait 2`
11. `try click_text Cancel`
12. `wait 10`
13. `click_text Auto #1`
14. `wait 10`
15. `try click_text Cancel`
16. `wait 30`
17. `click_text Heat-up`
18. `wait_s 60`
19. `shot heat-up-only`
20. `answer_dialog ~/Documents/KoperCAD/heat-up-only.kopercad`
21. `key ctrl+shift+s`
22. `wait 20`
23. `expect_file ~/Documents/KoperCAD/heat-up-only.kopercad 4000`
24. `open ~/Documents/KoperCAD/heat-up-only.kopercad`
25. `wait 20`
26. `click_text 3D #1`
27. `wait 30`
28. `key ctrl+k`
29. `wait 4`
30. `text show or hide heat`
31. `wait 6`
32. `key Enter`
33. `wait 5`
34. `try click_text Cancel`
35. `wait 10`
36. `expect "Saved result"`
37. `expect "2D heat-up estimate"`

- Expected: a control or text containing `2D heat-up estimate`
- Saw: not found in the widget tree



Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
