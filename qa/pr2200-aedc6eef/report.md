# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 4 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/ctarget/debug/kopercad`, built 1796213236 (unix time), source at git aedc6eef9a.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| A plug from the palette shows the Other half field in the Inspector (21271-plug-has-other-half-field) | Schematic | 1366x768 | pass | - | 1 |
| A plug from the palette shows the Other half field in the Inspector (1920) (21272-plug-has-other-half-field-1920) | Schematic | 1920x1080 | pass | - | 1 |
| A wire between two coils goes round a third coil between them (21275-wire-goes-round-the-coil-between) | Schematic | 1366x768 | pass | - | 1 |
| A wire between two coils goes round a third coil between them (1920) (21276-wire-goes-round-the-coil-between-1920) | Schematic | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
