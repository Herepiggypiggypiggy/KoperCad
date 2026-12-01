Code under test: source at git 8cd0603c (crates/novo-cli/src/qa.rs and docs). The git hash in the report header below is a later commit of the same branch that only adds scenario 736b and these evidence files (`git diff 8cd0603c HEAD -- crates` is empty).

# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 4 run(s): 4 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796127609 (unix time), source at git a99a807bba.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| A wire under way: the tool rail stays put and Select still works (736-wire-with-the-rail) | Schematic | 1366x768 | pass | - | 4 |
| A wire under way: the tool rail stays put and Select still works (1920x1080) (736b-wire-with-the-rail-1920) | Schematic | 1920x1080 | pass | - | 4 |
| A wire in progress is cancelled by Esc or right click (790-wire-cancel-by-esc-and-right-click) | Schematic | 1366x768 | pass | - | 4 |
| A wire in progress is cancelled by Esc or right click (1920x1080) (790b-wire-cancel-by-esc-and-right-click-1920) | Schematic | 1920x1080 | pass | - | 4 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
