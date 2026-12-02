# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 3 run(s): 0 passed, 3 failed; 10 finding(s) (10 blocking, S1 to S3).

Program: `/tmp/ctarget-main/debug/kopercad`, built 1796227704 (unix time), source at git 2e61ee4193.

App: 1920.0x1080.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Save changes? at its smallest width (1920): title, text and Save, Don't save, Cancel stay in view (1106-save-changes-minimum-1920) | Windows | 1920x1080 | fail | F-001, F-002, F-003, F-004, F-005, F-006, F-007, F-008 | 11 |
| Opening a docked panel (Preferences) after drawing leaves the zoom and the drawing where they were (21601-docked-panel-keeps-the-zoom) | Schematic | 1366x768 | fail | F-009 | 2 |
| (1920) Opening a docked panel (Preferences) after drawing leaves the zoom and the drawing where they were (21602-docked-panel-keeps-the-zoom-1920) | Schematic | 1920x1080 | fail | F-010 | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Windows | 1920x1080 | `K1` not in the project data | shots/1106-save-changes-minimum-1920-1920x1080-01-finding-1.png |
| F-002 | S3 | Windows | 1920x1080 | `Unsaved changes` not on screen | shots/1106-save-changes-minimum-1920-1920x1080-02-finding-2.png |
| F-003 | S3 | Windows | 1920x1080 | `Save changes?` not on screen | shots/1106-save-changes-minimum-1920-1920x1080-04-finding-3.png |
| F-004 | S3 | Windows | 1920x1080 | `Don't save` not on screen | shots/1106-save-changes-minimum-1920-1920x1080-05-finding-4.png |
| F-005 | S3 | Windows | 1920x1080 | `Save changes?` not on screen | shots/1106-save-changes-minimum-1920-1920x1080-06-finding-5.png |
| F-006 | S3 | Windows | 1920x1080 | `Save changes?` not on screen | shots/1106-save-changes-minimum-1920-1920x1080-08-finding-6.png |
| F-007 | S3 | Windows | 1920x1080 | `Cancel` not on screen | shots/1106-save-changes-minimum-1920-1920x1080-09-finding-7.png |
| F-008 | S3 | Windows | 1920x1080 | step failed: click_text Cancel | shots/1106-save-changes-minimum-1920-1920x1080-11-finding-8.png |
| F-009 | S3 | Schematic | 1366x768 | `Zoom 57%` not on screen | shots/21601-docked-panel-keeps-the-zoom-1366x768-02-finding-9.png |
| F-010 | S3 | Schematic | 1920x1080 | `Zoom 85%` not on screen | shots/21602-docked-panel-keeps-the-zoom-1920-1920x1080-02-finding-10.png |

### F-001 S3 `K1` not in the project data

Scenario `1106-save-changes-minimum-1920` at 1920x1080. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+n`
3. `wait 20`
4. `key q`
5. `wait 4`
6. `text circuit breaker`
7. `wait 6`
8. `click_text "Miniature circuit breaker, 3-pole" Button`
9. `wait 6`
10. `click 450 200`
11. `wait 6`
12. `key Escape`
13. `answer_dialog ~/Documents/KoperCAD/unsaved-edits.kopercad`
14. `key ctrl+s`
15. `wait 20`
16. `expect_file ~/Documents/KoperCAD/unsaved-edits.kopercad 4000`
17. `expect "Saved"`
18. `key q`
19. `wait 4`
20. `text contactor`
21. `wait 6`
22. `click_text "Contactor main contacts, 3-pole" Button`
23. `wait 6`
24. `click 450 350`
25. `wait 6`
26. `key Escape`
27. `expect_scene K1`

- Expected: the scene dump contains `K1`
- Saw: not found

![F-001](shots/1106-save-changes-minimum-1920-1920x1080-01-finding-1.png)

### F-002 S3 `Unsaved changes` not on screen

Scenario `1106-save-changes-minimum-1920` at 1920x1080. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+n`
3. `wait 20`
4. `key q`
5. `wait 4`
6. `text circuit breaker`
7. `wait 6`
8. `click_text "Miniature circuit breaker, 3-pole" Button`
9. `wait 6`
10. `click 450 200`
11. `wait 6`
12. `key Escape`
13. `answer_dialog ~/Documents/KoperCAD/unsaved-edits.kopercad`
14. `key ctrl+s`
15. `wait 20`
16. `expect_file ~/Documents/KoperCAD/unsaved-edits.kopercad 4000`
17. `expect "Saved"`
18. `key q`
19. `wait 4`
20. `text contactor`
21. `wait 6`
22. `click_text "Contactor main contacts, 3-pole" Button`
23. `wait 6`
24. `click 450 350`
25. `wait 6`
26. `key Escape`
27. `expect_scene K1`
28. `expect "Unsaved changes"`

- Expected: a control or text containing `Unsaved changes`
- Saw: not found in the widget tree

![F-002](shots/1106-save-changes-minimum-1920-1920x1080-02-finding-2.png)

### F-003 S3 `Save changes?` not on screen

Scenario `1106-save-changes-minimum-1920` at 1920x1080. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+n`
3. `wait 20`
4. `key q`
5. `wait 4`
6. `text circuit breaker`
7. `wait 6`
8. `click_text "Miniature circuit breaker, 3-pole" Button`
9. `wait 6`
10. `click 450 200`
11. `wait 6`
12. `key Escape`
13. `answer_dialog ~/Documents/KoperCAD/unsaved-edits.kopercad`
14. `key ctrl+s`
15. `wait 20`
16. `expect_file ~/Documents/KoperCAD/unsaved-edits.kopercad 4000`
17. `expect "Saved"`
18. `key q`
19. `wait 4`
20. `text contactor`
21. `wait 6`
22. `click_text "Contactor main contacts, 3-pole" Button`
23. `wait 6`
24. `click 450 350`
25. `wait 6`
26. `key Escape`
27. `expect_scene K1`
28. `expect "Unsaved changes"`
29. `shot edited-not-saved`
30. `key ctrl+k`
31. `wait 6`
32. `text close project`
33. `wait 8`
34. `key Enter`
35. `wait 20`
36. `expect "Save changes?"`

- Expected: a control or text containing `Save changes?`
- Saw: not found in the widget tree

![F-003](shots/1106-save-changes-minimum-1920-1920x1080-04-finding-3.png)

### F-004 S3 `Don't save` not on screen

Scenario `1106-save-changes-minimum-1920` at 1920x1080. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+n`
3. `wait 20`
4. `key q`
5. `wait 4`
6. `text circuit breaker`
7. `wait 6`
8. `click_text "Miniature circuit breaker, 3-pole" Button`
9. `wait 6`
10. `click 450 200`
11. `wait 6`
12. `key Escape`
13. `answer_dialog ~/Documents/KoperCAD/unsaved-edits.kopercad`
14. `key ctrl+s`
15. `wait 20`
16. `expect_file ~/Documents/KoperCAD/unsaved-edits.kopercad 4000`
17. `expect "Saved"`
18. `key q`
19. `wait 4`
20. `text contactor`
21. `wait 6`
22. `click_text "Contactor main contacts, 3-pole" Button`
23. `wait 6`
24. `click 450 350`
25. `wait 6`
26. `key Escape`
27. `expect_scene K1`
28. `expect "Unsaved changes"`
29. `shot edited-not-saved`
30. `key ctrl+k`
31. `wait 6`
32. `text close project`
33. `wait 8`
34. `key Enter`
35. `wait 20`
36. `expect "Save changes?"`
37. `expect "Don't save"`

- Expected: a control or text containing `Don't save`
- Saw: not found in the widget tree

![F-004](shots/1106-save-changes-minimum-1920-1920x1080-05-finding-4.png)

### F-005 S3 `Save changes?` not on screen

Scenario `1106-save-changes-minimum-1920` at 1920x1080. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+n`
3. `wait 20`
4. `key q`
5. `wait 4`
6. `text circuit breaker`
7. `wait 6`
8. `click_text "Miniature circuit breaker, 3-pole" Button`
9. `wait 6`
10. `click 450 200`
11. `wait 6`
12. `key Escape`
13. `answer_dialog ~/Documents/KoperCAD/unsaved-edits.kopercad`
14. `key ctrl+s`
15. `wait 20`
16. `expect_file ~/Documents/KoperCAD/unsaved-edits.kopercad 4000`
17. `expect "Saved"`
18. `key q`
19. `wait 4`
20. `text contactor`
21. `wait 6`
22. `click_text "Contactor main contacts, 3-pole" Button`
23. `wait 6`
24. `click 450 350`
25. `wait 6`
26. `key Escape`
27. `expect_scene K1`
28. `expect "Unsaved changes"`
29. `shot edited-not-saved`
30. `key ctrl+k`
31. `wait 6`
32. `text close project`
33. `wait 8`
34. `key Enter`
35. `wait 20`
36. `expect "Save changes?"`
37. `expect "Don't save"`
38. `expect "Save changes?"`

- Expected: a control or text containing `Save changes?`
- Saw: not found in the widget tree

![F-005](shots/1106-save-changes-minimum-1920-1920x1080-06-finding-5.png)

### F-006 S3 `Save changes?` not on screen

Scenario `1106-save-changes-minimum-1920` at 1920x1080. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+n`
3. `wait 20`
4. `key q`
5. `wait 4`
6. `text circuit breaker`
7. `wait 6`
8. `click_text "Miniature circuit breaker, 3-pole" Button`
9. `wait 6`
10. `click 450 200`
11. `wait 6`
12. `key Escape`
13. `answer_dialog ~/Documents/KoperCAD/unsaved-edits.kopercad`
14. `key ctrl+s`
15. `wait 20`
16. `expect_file ~/Documents/KoperCAD/unsaved-edits.kopercad 4000`
17. `expect "Saved"`
18. `key q`
19. `wait 4`
20. `text contactor`
21. `wait 6`
22. `click_text "Contactor main contacts, 3-pole" Button`
23. `wait 6`
24. `click 450 350`
25. `wait 6`
26. `key Escape`
27. `expect_scene K1`
28. `expect "Unsaved changes"`
29. `shot edited-not-saved`
30. `key ctrl+k`
31. `wait 6`
32. `text close project`
33. `wait 8`
34. `key Enter`
35. `wait 20`
36. `expect "Save changes?"`
37. `expect "Don't save"`
38. `expect "Save changes?"`
39. `shot asks-home`
40. `drag 1157 528 200 528`
41. `wait 10`
42. `expect "Save changes?"`

- Expected: a control or text containing `Save changes?`
- Saw: not found in the widget tree

![F-006](shots/1106-save-changes-minimum-1920-1920x1080-08-finding-6.png)

### F-007 S3 `Cancel` not on screen

Scenario `1106-save-changes-minimum-1920` at 1920x1080. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+n`
3. `wait 20`
4. `key q`
5. `wait 4`
6. `text circuit breaker`
7. `wait 6`
8. `click_text "Miniature circuit breaker, 3-pole" Button`
9. `wait 6`
10. `click 450 200`
11. `wait 6`
12. `key Escape`
13. `answer_dialog ~/Documents/KoperCAD/unsaved-edits.kopercad`
14. `key ctrl+s`
15. `wait 20`
16. `expect_file ~/Documents/KoperCAD/unsaved-edits.kopercad 4000`
17. `expect "Saved"`
18. `key q`
19. `wait 4`
20. `text contactor`
21. `wait 6`
22. `click_text "Contactor main contacts, 3-pole" Button`
23. `wait 6`
24. `click 450 350`
25. `wait 6`
26. `key Escape`
27. `expect_scene K1`
28. `expect "Unsaved changes"`
29. `shot edited-not-saved`
30. `key ctrl+k`
31. `wait 6`
32. `text close project`
33. `wait 8`
34. `key Enter`
35. `wait 20`
36. `expect "Save changes?"`
37. `expect "Don't save"`
38. `expect "Save changes?"`
39. `shot asks-home`
40. `drag 1157 528 200 528`
41. `wait 10`
42. `expect "Save changes?"`
43. `expect "Cancel"`

- Expected: a control or text containing `Cancel`
- Saw: not found in the widget tree

![F-007](shots/1106-save-changes-minimum-1920-1920x1080-09-finding-7.png)

### F-008 S3 step failed: click_text Cancel

Scenario `1106-save-changes-minimum-1920` at 1920x1080. Kind: step.

Steps:

1. `fresh`
2. `key ctrl+n`
3. `wait 20`
4. `key q`
5. `wait 4`
6. `text circuit breaker`
7. `wait 6`
8. `click_text "Miniature circuit breaker, 3-pole" Button`
9. `wait 6`
10. `click 450 200`
11. `wait 6`
12. `key Escape`
13. `answer_dialog ~/Documents/KoperCAD/unsaved-edits.kopercad`
14. `key ctrl+s`
15. `wait 20`
16. `expect_file ~/Documents/KoperCAD/unsaved-edits.kopercad 4000`
17. `expect "Saved"`
18. `key q`
19. `wait 4`
20. `text contactor`
21. `wait 6`
22. `click_text "Contactor main contacts, 3-pole" Button`
23. `wait 6`
24. `click 450 350`
25. `wait 6`
26. `key Escape`
27. `expect_scene K1`
28. `expect "Unsaved changes"`
29. `shot edited-not-saved`
30. `key ctrl+k`
31. `wait 6`
32. `text close project`
33. `wait 8`
34. `key Enter`
35. `wait 20`
36. `expect "Save changes?"`
37. `expect "Don't save"`
38. `expect "Save changes?"`
39. `shot asks-home`
40. `drag 1157 528 200 528`
41. `wait 10`
42. `expect "Save changes?"`
43. `expect "Cancel"`
44. `shot save-changes-minimum`
45. `check_layout`
46. `click_text Cancel`

- Expected: the step runs
- Saw: no enabled widget labelled `Cancel` (match 1)

![F-008](shots/1106-save-changes-minimum-1920-1920x1080-11-finding-8.png)

### F-009 S3 `Zoom 57%` not on screen

Scenario `21601-docked-panel-keeps-the-zoom` at 1366x768. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key q`
4. `text lamp`
5. `key Return`
6. `click 400 250`
7. `wait 10`
8. `key Escape`
9. `wait 6`
10. `key Escape`
11. `wait 6`
12. `expect "Zoom 57%"`
13. `key ctrl+k`
14. `wait 4`
15. `text preferences`
16. `wait 6`
17. `key Return`
18. `wait 20`
19. `shot docked`
20. `expect "Zoom 57%"`

- Expected: a control or text containing `Zoom 57%`
- Saw: not found in the widget tree

![F-009](shots/21601-docked-panel-keeps-the-zoom-1366x768-02-finding-9.png)

### F-010 S3 `Zoom 85%` not on screen

Scenario `21602-docked-panel-keeps-the-zoom-1920` at 1920x1080. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key q`
4. `text lamp`
5. `key Return`
6. `click 590 322`
7. `wait 10`
8. `key Escape`
9. `wait 6`
10. `key Escape`
11. `wait 6`
12. `expect "Zoom 85%"`
13. `key ctrl+k`
14. `wait 4`
15. `text preferences`
16. `wait 6`
17. `key Return`
18. `wait 20`
19. `shot docked`
20. `expect "Zoom 85%"`

- Expected: a control or text containing `Zoom 85%`
- Saw: not found in the widget tree

![F-010](shots/21602-docked-panel-keeps-the-zoom-1920-1920x1080-02-finding-10.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
