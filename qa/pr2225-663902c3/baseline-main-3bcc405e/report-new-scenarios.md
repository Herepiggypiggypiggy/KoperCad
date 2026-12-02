# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 1 passed, 1 failed; 1 finding(s) (1 blocking, S1 to S3).

Program: `/tmp/ctarget-main/debug/kopercad`, built 1796220471 (unix time), source at git 3bcc405e56.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| R turns a contactor coil that was picked next to its pin, where the click also starts a wire (21595-r-turns-a-coil-picked-at-its-pin) | Schematic | 1366x768 | pass | - | 1 |
| (1920) R turns a contactor coil that was picked next to its pin, where the click also starts a wire (21596-r-turns-a-coil-picked-at-its-pin-1920) | Schematic | 1920x1080 | fail | F-001 | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Schematic | 1920x1080 | `R90` not in the project data | shots/21596-r-turns-a-coil-picked-at-its-pin-1920-1920x1080-02-finding-1.png |

### F-001 S3 `R90` not in the project data

Scenario `21596-r-turns-a-coil-picked-at-its-pin-1920` at 1920x1080. Kind: expect.

Steps:

1. `click_text "New project"`
2. `wait 20`
3. `key q`
4. `text contactor`
5. `key Return`
6. `click 1441 676`
7. `wait 10`
8. `key Escape`
9. `wait 6`
10. `key Escape`
11. `wait 6`
12. `click 1447 673`
13. `wait 10`
14. `expect_scene_not R90`
15. `key r`
16. `wait 10`
17. `shot turned`
18. `expect_scene R90`

- Expected: the scene dump contains `R90`
- Saw: not found

![F-001](shots/21596-r-turns-a-coil-picked-at-its-pin-1920-1920x1080-02-finding-1.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
