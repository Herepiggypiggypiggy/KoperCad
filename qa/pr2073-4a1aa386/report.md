# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 8 run(s): 6 passed, 2 failed; 6 finding(s) (4 blocking, S1 to S3).

Program: `/home/user/tgt/debug/kopercad`, built 1796113204 (unix time), source at git 4a1aa386b6.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Plate drawing PDF: a project name with characters Windows cannot store still exports to a safe file name (2161-plate-export-hostile-name) | Cabinet | 1366x768 | pass | - | 1 |
| Plate drawing PDF: a project name with characters Windows cannot store still exports to a safe file name (2161-plate-export-hostile-name) | Cabinet | 1920x1080 | pass | - | 1 |
| Wiring plan DXF and change report written and kept for inspection (47-export-files-wiring-dxf-change-report) | Reports | 1366x768 | fail | F-001, F-002 | 5 |
| Wiring plan DXF and change report written and kept for inspection (47-export-files-wiring-dxf-change-report) | Reports | 1920x1080 | fail | F-003, F-004 | 5 |
| Example project exports kept: page PDF, report PDF, page DXF, wire production, AutomationML (46-export-files-example) | Reports | 1366x768 | pass | - | 5 |
| Example project exports kept: page PDF, report PDF, page DXF, wire production, AutomationML (46-export-files-example) | Reports | 1920x1080 | pass | - | 5 |
| Print preview: actions in view, thumbnails drawn, print opens the preview (21-print-preview) | Reports | 1366x768 | pass | F-005 | 3 |
| Print preview: actions in view, thumbnails drawn, print opens the preview (21-print-preview) | Reports | 1920x1080 | pass | F-006 | 3 |

## Files kept

Exports the run wrote, copied next to this report:

- `files/2161-plate-export-hostile-name-1366x768-Ünïcödé_✓_日本語_a-b-c-d_-e-_-f--g_+CAB_plate.pdf`
- `files/2161-plate-export-hostile-name-1920x1080-Ünïcödé_✓_日本語_a-b-c-d_-e-_-f--g_+CAB_plate.pdf`
- `files/47-export-files-wiring-dxf-change-report-1366x768-door-cutouts_wiring_CAB.dxf`
- `files/47-export-files-wiring-dxf-change-report-1920x1080-door-cutouts_wiring_CAB.dxf`
- `files/46-export-files-example-1366x768-Motor_starter__example__page_1.pdf`
- `files/46-export-files-example-1366x768-Motor_starter__example__-_Table_of_contents.pdf`
- `files/46-export-files-example-1366x768-Motor_starter__example__-_1.dxf`
- `files/46-export-files-example-1366x768-Motor_starter__example__wire_production.xlsx`
- `files/46-export-files-example-1366x768-Motor_starter__example_.aml`
- `files/46-export-files-example-1920x1080-Motor_starter__example__page_1.pdf`
- `files/46-export-files-example-1920x1080-Motor_starter__example__-_Table_of_contents.pdf`
- `files/46-export-files-example-1920x1080-Motor_starter__example__-_1.dxf`
- `files/46-export-files-example-1920x1080-Motor_starter__example__wire_production.xlsx`
- `files/46-export-files-example-1920x1080-Motor_starter__example_.aml`

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S2 | Reports | 1366x768 | file `/tmp/kopercad-qa-open-*/door-cutouts changes A.pdf` missing or too small | shots/47-export-files-wiring-dxf-change-report-1366x768-03-finding-1.png |
| F-002 | S2 | Reports | 1366x768 | file `/tmp/kopercad-qa-open-*/door-cutouts changes A.pdf` missing, nothing to keep | shots/47-export-files-wiring-dxf-change-report-1366x768-04-finding-2.png |
| F-003 | S2 | Reports | 1920x1080 | file `/tmp/kopercad-qa-open-*/door-cutouts changes A.pdf` missing or too small | shots/47-export-files-wiring-dxf-change-report-1920x1080-03-finding-3.png |
| F-004 | S2 | Reports | 1920x1080 | file `/tmp/kopercad-qa-open-*/door-cutouts changes A.pdf` missing, nothing to keep | shots/47-export-files-wiring-dxf-change-report-1920x1080-04-finding-4.png |
| F-005 | S4 | Reports | 1366x768 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/21-print-preview-1366x768-03-finding-5.png |
| F-006 | S4 | Reports | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/21-print-preview-1920x1080-03-finding-6.png |

### F-001 S2 file `/tmp/kopercad-qa-open-*/door-cutouts changes A.pdf` missing or too small

Scenario `47-export-files-wiring-dxf-change-report` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/door-cutouts.novo`
2. `wait 20`
3. `click_text "Cabinet" #1`
4. `wait 15`
5. `key ctrl+k`
6. `wait 4`
7. `text Export wiring plan as DXF`
8. `wait 4`
9. `key Enter`
10. `wait 20`
11. `expect_file "/tmp/kopercad-qa-open-*/door-cutouts wiring CAB.dxf" 3000`
12. `keep_file "/tmp/kopercad-qa-open-*/door-cutouts wiring CAB.dxf"`
13. `shot wiring-dxf`
14. `key ctrl+k`
15. `wait 4`
16. `text Issue revision`
17. `wait 4`
18. `key Enter`
19. `wait 10`
20. `expect "Issue revision A"`
21. `text Test change for the change report`
22. `wait 3`
23. `key Enter`
24. `wait 15`
25. `shot issued`
26. `key ctrl+k`
27. `wait 4`
28. `text add card DI16 DQ8`
29. `wait 5`
30. `key Enter`
31. `wait 10`
32. `key ctrl+k`
33. `wait 4`
34. `text Export change report`
35. `wait 4`
36. `key Enter`
37. `wait 20`
38. `expect_file "/tmp/kopercad-qa-open-*/door-cutouts changes A.pdf" 1500`

- Expected: the file exists and has at least 1500 bytes
- Saw: 0 bytes

![F-001](shots/47-export-files-wiring-dxf-change-report-1366x768-03-finding-1.png)

### F-002 S2 file `/tmp/kopercad-qa-open-*/door-cutouts changes A.pdf` missing, nothing to keep

Scenario `47-export-files-wiring-dxf-change-report` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/door-cutouts.novo`
2. `wait 20`
3. `click_text "Cabinet" #1`
4. `wait 15`
5. `key ctrl+k`
6. `wait 4`
7. `text Export wiring plan as DXF`
8. `wait 4`
9. `key Enter`
10. `wait 20`
11. `expect_file "/tmp/kopercad-qa-open-*/door-cutouts wiring CAB.dxf" 3000`
12. `keep_file "/tmp/kopercad-qa-open-*/door-cutouts wiring CAB.dxf"`
13. `shot wiring-dxf`
14. `key ctrl+k`
15. `wait 4`
16. `text Issue revision`
17. `wait 4`
18. `key Enter`
19. `wait 10`
20. `expect "Issue revision A"`
21. `text Test change for the change report`
22. `wait 3`
23. `key Enter`
24. `wait 15`
25. `shot issued`
26. `key ctrl+k`
27. `wait 4`
28. `text add card DI16 DQ8`
29. `wait 5`
30. `key Enter`
31. `wait 10`
32. `key ctrl+k`
33. `wait 4`
34. `text Export change report`
35. `wait 4`
36. `key Enter`
37. `wait 20`
38. `expect_file "/tmp/kopercad-qa-open-*/door-cutouts changes A.pdf" 1500`
39. `keep_file "/tmp/kopercad-qa-open-*/door-cutouts changes A.pdf"`

- Expected: the export wrote the file
- Saw: not found

![F-002](shots/47-export-files-wiring-dxf-change-report-1366x768-04-finding-2.png)

### F-003 S2 file `/tmp/kopercad-qa-open-*/door-cutouts changes A.pdf` missing or too small

Scenario `47-export-files-wiring-dxf-change-report` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/door-cutouts.novo`
2. `wait 20`
3. `click_text "Cabinet" #1`
4. `wait 15`
5. `key ctrl+k`
6. `wait 4`
7. `text Export wiring plan as DXF`
8. `wait 4`
9. `key Enter`
10. `wait 20`
11. `expect_file "/tmp/kopercad-qa-open-*/door-cutouts wiring CAB.dxf" 3000`
12. `keep_file "/tmp/kopercad-qa-open-*/door-cutouts wiring CAB.dxf"`
13. `shot wiring-dxf`
14. `key ctrl+k`
15. `wait 4`
16. `text Issue revision`
17. `wait 4`
18. `key Enter`
19. `wait 10`
20. `expect "Issue revision A"`
21. `text Test change for the change report`
22. `wait 3`
23. `key Enter`
24. `wait 15`
25. `shot issued`
26. `key ctrl+k`
27. `wait 4`
28. `text add card DI16 DQ8`
29. `wait 5`
30. `key Enter`
31. `wait 10`
32. `key ctrl+k`
33. `wait 4`
34. `text Export change report`
35. `wait 4`
36. `key Enter`
37. `wait 20`
38. `expect_file "/tmp/kopercad-qa-open-*/door-cutouts changes A.pdf" 1500`

- Expected: the file exists and has at least 1500 bytes
- Saw: 0 bytes

![F-003](shots/47-export-files-wiring-dxf-change-report-1920x1080-03-finding-3.png)

### F-004 S2 file `/tmp/kopercad-qa-open-*/door-cutouts changes A.pdf` missing, nothing to keep

Scenario `47-export-files-wiring-dxf-change-report` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/door-cutouts.novo`
2. `wait 20`
3. `click_text "Cabinet" #1`
4. `wait 15`
5. `key ctrl+k`
6. `wait 4`
7. `text Export wiring plan as DXF`
8. `wait 4`
9. `key Enter`
10. `wait 20`
11. `expect_file "/tmp/kopercad-qa-open-*/door-cutouts wiring CAB.dxf" 3000`
12. `keep_file "/tmp/kopercad-qa-open-*/door-cutouts wiring CAB.dxf"`
13. `shot wiring-dxf`
14. `key ctrl+k`
15. `wait 4`
16. `text Issue revision`
17. `wait 4`
18. `key Enter`
19. `wait 10`
20. `expect "Issue revision A"`
21. `text Test change for the change report`
22. `wait 3`
23. `key Enter`
24. `wait 15`
25. `shot issued`
26. `key ctrl+k`
27. `wait 4`
28. `text add card DI16 DQ8`
29. `wait 5`
30. `key Enter`
31. `wait 10`
32. `key ctrl+k`
33. `wait 4`
34. `text Export change report`
35. `wait 4`
36. `key Enter`
37. `wait 20`
38. `expect_file "/tmp/kopercad-qa-open-*/door-cutouts changes A.pdf" 1500`
39. `keep_file "/tmp/kopercad-qa-open-*/door-cutouts changes A.pdf"`

- Expected: the export wrote the file
- Saw: not found

![F-004](shots/47-export-files-wiring-dxf-change-report-1920x1080-04-finding-4.png)

### F-005 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `21-print-preview` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 5`
5. `text print`
6. `wait 10`
7. `shot print-palette`
8. `key enter`
9. `wait 30`
10. `expect "Print preview and plot sets"`
11. `expect "Save PDF"`
12. `expect "Save every plot set"`
13. `expect "Design checks as a last page"`
14. `shot print-preview`
15. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '50  Cable diagram' over 'Design checks as a last page'; 'Fit to page' over 'Save PDF (11 pages, with checks)'; 'Fixed' over 'Save PDF (11 pages, with checks)'

![F-005](shots/21-print-preview-1366x768-03-finding-5.png)

### F-006 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `21-print-preview` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 5`
5. `text print`
6. `wait 10`
7. `shot print-palette`
8. `key enter`
9. `wait 30`
10. `expect "Print preview and plot sets"`
11. `expect "Save PDF"`
12. `expect "Save every plot set"`
13. `expect "Design checks as a last page"`
14. `shot print-preview`
15. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: ' New' over 'Sheets and reports'; 'Cables (1)' over 'Fit to page'; '50  Cable diagram' over 'Design checks as a last page'

![F-006](shots/21-print-preview-1920x1080-03-finding-6.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
