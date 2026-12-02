# KoperCAD QA run

Platform linux, window sizes 1920x1080. 1 run(s): 0 passed, 1 failed; 1 finding(s) (1 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796222734 (unix time), source at git 81cef43f9e.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Clicking the tip of an interruption arrow wires its pin (795-interruption-tip-connects) | Schematic | 1366x768 | fail | F-001 | 3 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Schematic | 1366x768 | `click a pin or wire to finish` not on screen | shots/795-interruption-tip-connects-1366x768-03-finding-1.png |

### F-001 S3 `click a pin or wire to finish` not on screen

Scenario `795-interruption-tip-connects` at 1366x768. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key q`
4. `text interruption`
5. `key Return`
6. `click 600 300`
7. `wait 5`
8. `key Escape`
9. `wait 5`
10. `shot placed`
11. `key w`
12. `wait 3`
13. `click 598 313`
14. `wait 5`
15. `shot wire-from-tip`
16. `expect "click a pin or wire to finish"`

- Expected: a control or text containing `click a pin or wire to finish`
- Saw: not found in the widget tree

![F-001](shots/795-interruption-tip-connects-1366x768-03-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
