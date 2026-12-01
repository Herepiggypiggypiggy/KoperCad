Code under test: source at git 8cd0603c (crates/novo-cli/src/qa.rs and docs). The git hash in the report header below is a later commit of the same branch that only adds scenario 736b and these evidence files (`git diff 8cd0603c HEAD -- crates` is empty).

# KoperCAD QA run

Platform linux, window sizes 1366x768. 1 run(s): 1 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796127304 (unix time), source at git 03b810467f.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| view sweep probe (sweep-view-22) | Windows | 1366x768 | pass | - | 0 |

## Sweeps

| Scenario | Size | Kind | Total | Ran | Unavailable | Not found | Crashed |
|---|---|---|---|---|---|---|---|
| sweep-view-22 | 1366x768 | commands | 22 | 22 | 0 | 0 | 0 |

Per-item results are in `results.json` under `sweeps`.

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
