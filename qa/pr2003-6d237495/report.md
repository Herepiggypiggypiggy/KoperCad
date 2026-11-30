# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 6 run(s): 6 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796054285 (unix time), source at git 6d2374958a.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Generate from a 96-row spec sheet keeps the Generate button in view (PR 2003) (9830-generate-96-rows) | Schematic | 1366x768 | pass | - | 1 |
| Generate from a 96-row spec sheet keeps the Generate button in view (PR 2003) (9830-generate-96-rows) | Schematic | 1920x1080 | pass | - | 1 |
| I/O list lists PLC channel symbols that have no card (PR 2003) (9831-io-list-symbols-without-card) | Reports | 1366x768 | pass | - | 1 |
| I/O list lists PLC channel symbols that have no card, 1920 (PR 2003) (9831b-io-list-symbols-without-card-1920) | Reports | 1920x1080 | pass | - | 1 |
| Cabinet Routes header: routed count with more in the project (PR 2003) (9832-routes-header-count) | Cabinet | 1366x768 | pass | - | 1 |
| Cabinet Routes header: routed count with more in the project (PR 2003) (9832-routes-header-count) | Cabinet | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.

## Evidence notes

- Source at git 6d2374958a8993d6c130683ee846917c8e19fec4 (see HEAD.txt); debug build, Linux, Xvfb software Vulkan. Rebuilt with the lesson embed touched.
- Pictures and logs are on the project mount: `/mnt/project-files/qa/pr2003-6d237495/` (not committed, public repo).
- Scenarios 9830 (Generate with a 96-row sheet), 9831 and 9831b (I/O list with channel symbols and no card), 9832 (Cabinet Routes header), at 1366x768 and 1920x1080. `check_layout` clean, 0 findings.
- Regressions: only these scenarios were run on this head; lesson tests and `novo-cli` tests pass. No full sweep baselined on clean main.
