# PR 2086: head vs clean main

Clean main: a028cd72abb9b7fdfab76f7ca99bd1c48cb7afca. PR source: a199435d9eb908955f2945f7c3eeda40b6125d67.
Scenarios whose name or title contains: problem, issue, check, calc, standard, pill, plus 9400, 9401, 9402 (problem triangles) and 9511, 9512 (EMC triangle popover). Both sizes, same machine, same method.

Scenarios run on both: 137 (scenario x size). Same result: 137. Different: 0.
Failing on both (pre-existing, not this PR): 13
Only on head (new scenarios): [('2086-issues-duplicate-tag-selects-both', '1366x768'), ('2086-issues-duplicate-tag-selects-both', '1920x1080'), ('2086b-triangle-steps-through-stacked-problems', '1366x768'), ('2086c-chips-one-warning', '1366x768'), ('2086c-chips-one-warning', '1920x1080'), ('2086d-issues-rows-say-planning-value', '1366x768'), ('2086d-issues-rows-say-planning-value', '1920x1080'), ('2086e-triangle-steps-1920', '1920x1080')]
Only on main: []
FAILS both:
  1580-controller-import-wizard 1366x768 fail
  1580-controller-import-wizard 1920x1080 fail
  2413-pin-names-company-templates-1920 1920x1080 fail
  36-run-card-checks-fixture 1366x768 fail
  36-run-card-checks-fixture 1920x1080 fail
  37-run-card-checks-1920 1366x768 fail
  37-run-card-checks-1920 1920x1080 fail
  7371-project-centre 1366x768 fail
  7371-project-centre 1920x1080 fail
  7391-help-popups-open 1366x768 fail
  7391b-help-popups-open-1920 1920x1080 fail
  9511-emc-triangles-popover-1366x768 1366x768 fail
  9512-emc-triangles-popover-1920x1080 1920x1080 fail
