# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 0 passed, 2 failed; 2 finding(s) (2 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796207902 (unix time), source at git 697473b245.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Hostile: new empty project, every workspace and report (604-hostile-empty-project-everything) | Hostile | 1366x768 | fail | F-001 | 8 |
| Hostile: new empty project, every workspace and report (604-hostile-empty-project-everything) | Hostile | 1920x1080 | fail | F-002 | 8 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Hostile | 1366x768 | `3D` is enabled | shots/604-hostile-empty-project-everything-1366x768-03-finding-1.png |
| F-002 | S3 | Hostile | 1920x1080 | `3D` is enabled | shots/604-hostile-empty-project-everything-1920x1080-03-finding-2.png |

### F-001 S3 `3D` is enabled

Scenario `604-hostile-empty-project-everything` at 1366x768. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+n`
3. `wait 20`
4. `shot empty`
5. `click_text Cabinet #1`
6. `wait 20`
7. `shot empty-cabinet`
8. `expect_disabled "3D"`

- Expected: `3D` is disabled
- Saw: the widget tree says enabled

![F-001](shots/604-hostile-empty-project-everything-1366x768-03-finding-1.png)

### F-002 S3 `3D` is enabled

Scenario `604-hostile-empty-project-everything` at 1920x1080. Kind: expect.

Steps:

1. `fresh`
2. `key ctrl+n`
3. `wait 20`
4. `shot empty`
5. `click_text Cabinet #1`
6. `wait 20`
7. `shot empty-cabinet`
8. `expect_disabled "3D"`

- Expected: `3D` is disabled
- Saw: the widget tree says enabled

![F-002](shots/604-hostile-empty-project-everything-1920x1080-03-finding-2.png)

Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
