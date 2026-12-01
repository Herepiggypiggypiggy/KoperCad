# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 1 run(s): 1 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-main/debug/kopercad`, built 1796137655 (unix time), source at git 917afda5ed.

> **WARNING: the program is older than the newest source file by 1773 s, it was built before the latest change** The pictures may not show the current code.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Parts window toolbar stays whole when the window is narrow (1366x768) (20914-parts-toolbar-wraps-when-narrow) | Parts | 1366x768 | pass | F-001 | 3 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Parts | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/20914-parts-toolbar-wraps-when-narrow-1366x768-03-finding-1.png |

### F-001 S4 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `20914-parts-toolbar-wraps-when-narrow` at 1366x768. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `key ctrl+k`
4. `wait 4`
5. `text parts`
6. `wait 6`
7. `key Enter`
8. `wait 30`
9. `expect "More"`
10. `shot parts-toolbar`
11. `check_layout`
12. `click 913 96`
13. `wait 30`
14. `expect "More"`
15. `expect "New part"`
16. `shot parts-docked-right`
17. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'All makers' over 'Import table…'; 'All makers' over 'Add CAD files…'

![F-001](shots/20914-parts-toolbar-wraps-when-narrow-1366x768-03-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
