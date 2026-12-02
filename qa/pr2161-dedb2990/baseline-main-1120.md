# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 1 run(s): 0 passed, 1 failed; 1 finding(s) (1 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796170165 (unix time), source at git 1f45c43c32.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Dock the Inspector with its title-bar buttons, move it between edges and float it again (1366x768) (1120-dock-inspector) | Windows | 1366x768 | fail | F-001 | 6 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Windows | 1366x768 | `Siemens` not on screen | shots/1120-dock-inspector-1366x768-05-finding-1.png |

### F-001 S3 `Siemens` not on screen

Scenario `1120-dock-inspector` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `click 353 246`
4. `wait 40`
5. `shot floating`
6. `click 1309 128`
7. `wait 30`
8. `expect "Siemens"`
9. `shot docked-right`
10. `check_layout`
11. `click 1261 74`
12. `wait 30`
13. `expect "Siemens"`
14. `shot docked-left`
15. `check_layout`
16. `click 293 74`
17. `wait 30`
18. `shot docked-bottom`
19. `check_layout`
20. `click 1321 520`
21. `wait 30`
22. `expect "Siemens"`

- Expected: a control or text containing `Siemens`
- Saw: not found in the widget tree


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
