# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 6 run(s): 6 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796051573 (unix time), source at git f8fd2704dd.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Generate from a 96-row spec sheet keeps the Generate button in view (PR 2003) (2003-generate-96-rows) | Schematic | 1366x768 | pass | - | 1 |
| Generate from a 96-row spec sheet keeps the Generate button in view (PR 2003) (2003-generate-96-rows) | Schematic | 1920x1080 | pass | - | 1 |
| I/O list lists PLC channel symbols that have no card (PR 2003) (2003-io-list-symbols-without-card) | Reports | 1366x768 | pass | - | 1 |
| Cabinet Routes header: routed count with more in the project (PR 2003) (2003-routes-header-count) | Cabinet | 1366x768 | pass | - | 1 |
| Cabinet Routes header: routed count with more in the project (PR 2003) (2003-routes-header-count) | Cabinet | 1920x1080 | pass | - | 1 |
| I/O list lists PLC channel symbols that have no card, 1920 (PR 2003) (2003b-io-list-symbols-without-card-1920) | Reports | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.

## Evidence notes

- Source at git f8fd2704dd0592bd6b1ade8d15c4b269457f9909 (see HEAD.txt); debug build, Linux, Xvfb software Vulkan.
- Pictures and logs are on the project mount: `/mnt/project-files/qa/pr2003-f8fd2704/` (not committed, public repo).
- Scenarios: I/O list with channel symbols and no card (1366x768, 1920x1080), Generate button in view with a 96-row spec sheet (both sizes), Cabinet Routes header with "N more in the project" (both sizes). `check_layout` is clean in all six runs, 0 findings.
- Regressions: only these new scenarios were run on this head; the wire-numbers and wire-routing lessons were regenerated or re-quoted and their tests pass (`novo-tests --test lessons`, `novo-app lesson`). The full scenario sweep was not baselined on clean main here.
