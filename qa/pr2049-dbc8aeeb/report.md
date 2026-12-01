# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/kopercad/target/debug/kopercad`, built 1796086561 (unix time), source at git dbc8aeeb5f.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| New cabinet window stays open, with its typed name, when the enclosure list opens (20491-new-cabinet-stays-open-with-enclosure-list) | Cabinet | 1366x768 | pass | - | 2 |
| New cabinet window stays open, with its typed name, when the enclosure list opens (20491-new-cabinet-stays-open-with-enclosure-list) | Cabinet | 1920x1080 | pass | - | 2 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.

## Note
Scenario `20491-new-cabinet-stays-open-with-enclosure-list`: the New cabinet window keeps its typed name (TANK) and stays open when "Edit the enclosure list..." opens the Enclosures panel; `expect` for "New cabinet", "Enclosures" and "TANK", then `check_layout` (clean). Run at 1366x768 and 1920x1080 from code head dbc8aeeb (HEAD.txt). Pictures are not committed.
