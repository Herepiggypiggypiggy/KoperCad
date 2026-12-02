# PR 2254 evidence: restructure QA gate

source at git 4a85459ca772b38c593c6798877cf776368fe559

Changes only scripts, qa/gates and docs; the gate was run on clean main 81ff3620f0e84d4fb9ce509302bd0ad0a7406e15 (scenarios and runner identical on this head). Sizes 1366x768 and 1920x1080.

- gate on clean main: PASS, 109 runs, 0 failed, 0 blocking findings, wall 2479 s (61 scenarios)
- guard proof (smoke list plus guard-must-fail): gate failed as required, "PROVED"
- full reports: /mnt/project-files/qa/lane7-gate-main-81ff3620/
- red on main, parked in restructure-pending.list: 11-journey-workshop-output, 12-journey-new-project (1920x1080), 795-interruption-tip-connects
