# KoperCAD QA run

Baseline: this run used the crates/ of main 697cd60c39ac5c728b47bc43cfdaadf06892967d (see COMPARISON.md); the line below shows the work-tree HEAD, not main.

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 1 passed, 1 failed; 1 finding(s) (1 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796218528 (unix time), source at git 0cefcf326b.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Escape with the F10 menu open closes only the menu, the next Escape closes Preferences (20920-escape-closes-the-menu-before-preferences) | Shell | 1366x768 | fail | F-001 | 4 |
| Escape with the F10 menu open closes only the menu, the next Escape closes Preferences (20920-escape-closes-the-menu-before-preferences) | Shell | 1920x1080 | pass | - | 3 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Shell | 1366x768 | `Appearance` not on screen | shots/20920-escape-closes-the-menu-before-preferences-1366x768-02-finding-1.png |

### F-001 S3 `Appearance` not on screen

Scenario `20920-escape-closes-the-menu-before-preferences` at 1366x768. Kind: expect.

Steps:

1. `open_starter_example`
2. `wait 30`
3. `key ctrl+k`
4. `wait 4`
5. `text preferences`
6. `wait 6`
7. `key Enter`
8. `wait 40`
9. `expect "Appearance"`
10. `key F10`
11. `wait 6`
12. `key Enter`
13. `wait 20`
14. `shot menu-open`
15. `expect "Preferences"`
16. `key Escape`
17. `wait 20`
18. `expect "Appearance"`

- Expected: a control or text containing `Appearance`
- Saw: not found in the widget tree

![F-001](shots/20920-escape-closes-the-menu-before-preferences-1366x768-02-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
