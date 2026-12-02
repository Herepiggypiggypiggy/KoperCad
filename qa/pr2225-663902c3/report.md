# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 4 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/ctarget/debug/kopercad`, built 1796223607 (unix time), source at git 663902c3.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| R turns a contactor coil that was picked next to its pin, where the click also starts a wire (21595-r-turns-a-coil-picked-at-its-pin) | Schematic | 1366x768 | pass | - | 1 |
| (1920) R turns a contactor coil that was picked next to its pin, where the click also starts a wire (21596-r-turns-a-coil-picked-at-its-pin-1920) | Schematic | 1920x1080 | pass | - | 1 |
| Hostile: every kind of key while a tool is half-finished (601-hostile-keys-in-odd-states) | Hostile | 1366x768 | pass | - | 6 |
| Hostile: every kind of key while a tool is half-finished (601-hostile-keys-in-odd-states) | Hostile | 1920x1080 | pass | - | 6 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
