# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 36 run(s): 36 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target/debug/kopercad`, built 1796125160 (unix time), source at git aaaf77b3f5.

Second run, scenario 2175 (title has no 'reports', run apart): Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Baseline, clean main edc8d6dba5, same sweep: Platform linux, window sizes 1366x768, 1920x1080. 30 run(s): 28 passed, 2 failed; 3 finding(s) (2 blocking, S1 to S3).

Scenario 88 fails on main and passes here: PR 2003 (commit ca866a4, merged to main on 2026-11-30) changed the I/O list empty text from 'no PLC channels' to 'Nothing to list yet: no PLC card and no PLC channel symbol is drawn'; this PR only updates the scenario's expected text, the app text is untouched.

## Scenarios
| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| My reports: Start from example renames the report to the example picked (2174-report-example-name-follows) | Reports | 1366x768 | pass | - | 3 |
| My reports: Start from example renames the report to the example picked (2174-report-example-name-follows) | Reports | 1920x1080 | pass | - | 3 |
| Reports: the Length (m) header shows in full in the bill of materials, cable schedule and cable diagram (2176-length-header-in-full) | Reports | 1366x768 | pass | - | 3 |
| Reports: the Length (m) header shows in full in the bill of materials, cable schedule and cable diagram (2176-length-header-in-full) | Reports | 1920x1080 | pass | - | 3 |
| My reports: a name the person typed stays when an example is picked (2177-report-typed-name-stays) | Reports | 1366x768 | pass | - | 2 |
| My reports: a name the person typed stays when an example is picked (2177-report-typed-name-stays) | Reports | 1920x1080 | pass | - | 2 |
| Reports > I/O list on a project with no PLC says how to get rows (88-empty-io-list-hint) | Reports | 1366x768 | pass | - | 1 |
| Reports > I/O list on a project with no PLC says how to get rows (88-empty-io-list-hint) | Reports | 1920x1080 | pass | - | 1 |
| Report designer: a built-in template says Duplicate first; wire production page command (2175-designer-builtin-name-locked-and-wire-page) | Reports | 1366x768 | pass | - | 2 |
| Report designer: a built-in template says Duplicate first; wire production page command (2175-designer-builtin-name-locked-and-wire-page) | Reports | 1920x1080 | pass | F-001 | 3 |
