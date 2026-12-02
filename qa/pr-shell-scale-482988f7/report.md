# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 3 run(s): 3 passed, 0 failed; 2 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796222252 (unix time), source at git 482988f7a6.

App: 683.0x384.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Preferences in a window 683 points wide (1366x768 at 200 % interface size): title and values whole (20923-preferences-at-683-points) | Layout | 683x384 | pass | - | 1 |
| Preferences and the status bar at 200 % interface size (1901-prefs-interface-200) | Layout | 1366x768 | pass | - | 4 |
| Preferences and the status bar at 200 % interface size (1901-prefs-interface-200) | Layout | 1920x1080 | pass | F-001, F-002 | 6 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Layout | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1901-prefs-interface-200-1920x1080-03-finding-1.png |
| F-002 | S4 | Layout | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1901-prefs-interface-200-1920x1080-05-finding-2.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1901-prefs-interface-200` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `shot preferences-100`
10. `click_text "200%"`
11. `wait 12`
12. `shot preferences-200-refit`
13. `expect "Interface size"`
14. `expect_enabled Done`
15. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Pages' over 'Expand'

![F-001](shots/1901-prefs-interface-200-1920x1080-03-finding-1.png)

### F-002 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `1901-prefs-interface-200` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open_starter_example`
2. `wait 20`
3. `key ctrl+k`
4. `wait 6`
5. `text preferences`
6. `wait 8`
7. `key Enter`
8. `wait 10`
9. `shot preferences-100`
10. `click_text "200%"`
11. `wait 12`
12. `shot preferences-200-refit`
13. `expect "Interface size"`
14. `expect_enabled Done`
15. `check_layout`
16. `click_text Done`
17. `wait 10`
18. `shot status-bar-200`
19. `check_layout`

- Expected: every control fully visible and not overlapped
- Saw: 'Pages' over 'Expand'

![F-002](shots/1901-prefs-interface-200-1920x1080-05-finding-2.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
