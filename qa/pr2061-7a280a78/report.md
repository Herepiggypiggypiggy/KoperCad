# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 8 run(s): 8 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target/debug/kopercad`, built 1796100411 (unix time), source at git 7a280a7885.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Cabinet Routes: a stated wire outside the entry raises the rows of the supply leads (2103-routes-stated-outside) | Cabinet | 1366x768 | pass | - | 3 |
| Cabinet Routes (1920): a stated wire outside the entry raises the rows of the supply leads (2104-routes-stated-outside-1920) | Cabinet | 1920x1080 | pass | - | 3 |
| Cabinet Routes panel: each chip stays whole on its own line (2172-routes-chips-one-per-line) | Cabinet | 1366x768 | pass | - | 1 |
| Cabinet Routes panel: each chip stays whole on its own line (2172-routes-chips-one-per-line) | Cabinet | 1920x1080 | pass | - | 1 |
| Cabinet Routes panel: warnings are count chips with a fix button (9510-routes-count-chips) | Cabinet | 1366x768 | pass | - | 2 |
| Cabinet Routes panel: warnings are count chips with a fix button (9510-routes-count-chips) | Cabinet | 1920x1080 | pass | - | 2 |
| Cabinet Routes header: routed count with more in the project (PR 2003) (9832-routes-header-count) | Cabinet | 1366x768 | pass | - | 1 |
| Cabinet Routes header: routed count with more in the project (PR 2003) (9832-routes-header-count) | Cabinet | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
