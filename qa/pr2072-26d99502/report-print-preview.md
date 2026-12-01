# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 4 passed, 0 failed; 4 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/ct/debug/kopercad`, built 1796110564 (unix time), source at git 26d99502ca.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Print preview shows the 3D picture page with its image (186871-print-preview-3d-picture) | Reports | 1366x768 | pass | F-001 | 4 |
| Print preview shows the 3D picture page with its image (186871-print-preview-3d-picture) | Reports | 1920x1080 | pass | F-002 | 4 |
| Print preview: actions in view, thumbnails drawn, print opens the preview (21-print-preview) | Reports | 1366x768 | pass | F-003 | 3 |
| Print preview: actions in view, thumbnails drawn, print opens the preview (21-print-preview) | Reports | 1920x1080 | pass | F-004 | 3 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Reports | 1366x768 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/186871-print-preview-3d-picture-1366x768-03-finding-1.png |
| F-002 | S4 | Reports | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/186871-print-preview-3d-picture-1920x1080-03-finding-2.png |
| F-003 | S4 | Reports | 1366x768 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/21-print-preview-1366x768-03-finding-3.png |
| F-004 | S4 | Reports | 1920x1080 | 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/21-print-preview-1920x1080-03-finding-4.png |

### F-001 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `186871-print-preview-3d-picture` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 5`
5. `text print`
6. `wait 10`
7. `key enter`
8. `wait 40`
9. `expect "Print preview and plot sets"`
10. `expect "3D picture of the cabinet"`
11. `shot before-ticked`
12. `click_text "3D picture of the cabinet"`
13. `wait 30`
14. `shot picture-ticked`
15. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: '50  Cable diagram' over 'Design checks as a last page'; 'Fit to page' over 'Save PDF (12 pages, with checks)'; 'Fixed' over 'Save PDF (12 pages, with checks)'

![F-001](shots/186871-print-preview-3d-picture-1366x768-03-finding-1.png)

### F-002 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `186871-print-preview-3d-picture` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 5`
5. `text print`
6. `wait 10`
7. `key enter`
8. `wait 40`
9. `expect "Print preview and plot sets"`
10. `expect "3D picture of the cabinet"`
11. `shot before-ticked`
12. `click_text "3D picture of the cabinet"`
13. `wait 30`
14. `shot picture-ticked`
15. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: ' New' over 'Sheets and reports'; 'Cables (1)' over 'Fit to page'; '50  Cable diagram' over 'Design checks as a last page'

![F-002](shots/186871-print-preview-3d-picture-1920x1080-03-finding-2.png)

### F-003 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-003](shots/21-print-preview-1366x768-03-finding-3.png)

### F-004 S4 3 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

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

![F-004](shots/21-print-preview-1920x1080-03-finding-4.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
