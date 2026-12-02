# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 0 passed, 2 failed; 2 finding(s) (2 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796186308 (unix time), source at git ca6bd9506c.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Heat preview on a big sealed cabinet reads near the 2D model, not 20 K over it (2062-heat-preview-follows-enclosure-size) | Cabinet | 1366x768 | fail | F-001 | 2 |
| Heat preview on a big sealed cabinet reads near the 2D model, not 20 K over it (2062-heat-preview-follows-enclosure-size) | Cabinet | 1920x1080 | fail | F-002 | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S3 | Cabinet | 1366x768 | `peak 12` not in the project data | shots/2062-heat-preview-follows-enclosure-size-1366x768-02-finding-1.png |
| F-002 | S3 | Cabinet | 1920x1080 | `peak 12` not in the project data | shots/2062-heat-preview-follows-enclosure-size-1920x1080-02-finding-2.png |

### F-001 S3 `peak 12` not in the project data

Scenario `2062-heat-preview-follows-enclosure-size` at 1366x768. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 30`
3. `click_text Cabinet #1`
4. `wait 30`
5. `key shift+h`
6. `wait 60`
7. `shot preview-big-cabinet`
8. `expect "Preview, not a solver result"`
9. `expect_scene "peak 12"`

- Expected: the scene dump contains `peak 12`
- Saw: not found


### F-002 S3 `peak 12` not in the project data

Scenario `2062-heat-preview-follows-enclosure-size` at 1920x1080. Kind: expect.

Steps:

1. `open qa/fixtures/cabinet-cooling-advice.novo`
2. `wait 30`
3. `click_text Cabinet #1`
4. `wait 30`
5. `key shift+h`
6. `wait 60`
7. `shot preview-big-cabinet`
8. `expect "Preview, not a solver result"`
9. `expect_scene "peak 12"`

- Expected: the scene dump contains `peak 12`
- Saw: not found


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
