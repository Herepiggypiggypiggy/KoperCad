# KoperCAD QA run

Platform linux, window sizes 1920x1080. 1 run(s): 0 passed, 1 failed; 3 finding(s) (3 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796222734 (unix time), source at git 81cef43f9e.

App: 1920.0x1080.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Journey: new project, place parts by keyboard, check, save, reopen (12-journey-new-project) | Journeys | 1920x1080 | fail | F-001, F-002, F-003 | 9 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Journeys | 1920x1080 | `F1` not in the project data | shots/12-journey-new-project-1920x1080-03-finding-1.png |
| F-002 | S3 | Journeys | 1920x1080 | `K1` not in the project data | shots/12-journey-new-project-1920x1080-04-finding-2.png |
| F-003 | S3 | Journeys | 1920x1080 | `K1` not in the project data | shots/12-journey-new-project-1920x1080-08-finding-3.png |

### F-001 S3 `F1` not in the project data

Scenario `12-journey-new-project` at 1920x1080. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+n`
3. `wait 20`
4. `shot new-project`
5. `key q`
6. `wait 4`
7. `text circuit breaker`
8. `wait 6`
9. `click_text "Miniature circuit breaker, 3-pole" Button`
10. `wait 6`
11. `click 450 200`
12. `wait 6`
13. `key Escape`
14. `key q`
15. `wait 4`
16. `text contactor`
17. `wait 6`
18. `click_text "Contactor main contacts, 3-pole" Button`
19. `wait 6`
20. `click 450 350`
21. `wait 6`
22. `key Escape`
23. `shot placed`
24. `expect_scene F1`

- Expected: the scene dump contains `F1`
- Saw: not found

![F-001](shots/12-journey-new-project-1920x1080-03-finding-1.png)

### F-002 S3 `K1` not in the project data

Scenario `12-journey-new-project` at 1920x1080. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+n`
3. `wait 20`
4. `shot new-project`
5. `key q`
6. `wait 4`
7. `text circuit breaker`
8. `wait 6`
9. `click_text "Miniature circuit breaker, 3-pole" Button`
10. `wait 6`
11. `click 450 200`
12. `wait 6`
13. `key Escape`
14. `key q`
15. `wait 4`
16. `text contactor`
17. `wait 6`
18. `click_text "Contactor main contacts, 3-pole" Button`
19. `wait 6`
20. `click 450 350`
21. `wait 6`
22. `key Escape`
23. `shot placed`
24. `expect_scene F1`
25. `expect_scene K1`

- Expected: the scene dump contains `K1`
- Saw: not found

![F-002](shots/12-journey-new-project-1920x1080-04-finding-2.png)

### F-003 S3 `K1` not in the project data

Scenario `12-journey-new-project` at 1920x1080. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+n`
3. `wait 20`
4. `shot new-project`
5. `key q`
6. `wait 4`
7. `text circuit breaker`
8. `wait 6`
9. `click_text "Miniature circuit breaker, 3-pole" Button`
10. `wait 6`
11. `click 450 200`
12. `wait 6`
13. `key Escape`
14. `key q`
15. `wait 4`
16. `text contactor`
17. `wait 6`
18. `click_text "Contactor main contacts, 3-pole" Button`
19. `wait 6`
20. `click 450 350`
21. `wait 6`
22. `key Escape`
23. `shot placed`
24. `expect_scene F1`
25. `expect_scene K1`
26. `check_layout`
27. `check_blank placed`
28. `click_text Check #1`
29. `wait 6`
30. `shot check-menu`
31. `key Escape`
32. `answer_dialog ~/Documents/KoperCAD/new-project.kopercad`
33. `key ctrl+s`
34. `wait 20`
35. `shot saved`
36. `expect_file ~/Documents/KoperCAD/new-project.kopercad 4000`
37. `check_layout`
38. `open ~/Documents/KoperCAD/new-project.kopercad`
39. `wait 20`
40. `expect_scene K1`

- Expected: the scene dump contains `K1`
- Saw: not found

![F-003](shots/12-journey-new-project-1920x1080-08-finding-3.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
