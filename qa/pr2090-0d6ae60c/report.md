# PR 2090 evidence (source at git 0d6ae60cbfa10564280377ed9a7bcae7566275a8)

Built from this head, 1366x768 and 1920x1080. Pictures: /mnt/project-files/qa/pr2090-0d6ae60c/shots/

9 runs (223, 210, 9500, 9501, 186727, 186730), 0 failed, 0 findings, check_layout in each.

| Claim | Scenario | Result |
| --- | --- | --- |
| About: the network list is behind its "?", the Close button stays in view at 1366x768 | 210 | pass, both sizes |
| Place macro: one toast "Placed ... · N devices without a part" with Choose parts | 223, 9500, 9501 | pass |
| Import spreadsheet panel: no baseline note once, footer wraps, Outdated notice | 186727, 186730 | pass |

Covered by tests, not pictures: addons pack refuses a missing file (novo-addons store_flow), hot journal message (novo-storage save_targets), PLC export note (novo-cli cli), .ods text and conductor hints (novo-parts). Not covered by a picture: the 100,000-row table dialog at 1366 (the line now wraps; no 100,000-row fixture is committed). Tests of the changed crates and the novo-app lib pass; clippy clean.
